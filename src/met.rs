//! Linux adapter for MET Locationforecast. No network I/O on the frame thread.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pixel_weather::weather::{Conditions, Precipitation, Sky};
use pixel_weather::{PanelTheme, Rgb};
use serde::{Deserialize, Serialize};

use crate::options::{Mode, Options};

const ENDPOINT: &str = "https://api.met.no/weatherapi/locationforecast/2.0/complete";
const UPDATE: Duration = Duration::from_secs(30);
const BODY_LIMIT: u64 = 512 * 1024;
const RETRY: i64 = 15 * 60;
const DEFAULT_CACHE_TIME: i64 = 30 * 60;
const MAX_STALE: i64 = 48 * 3600;
// Give the panel enough UTC points to group seven future local days, even at DST.
const DAILY_WINDOW: i64 = 8 * 86400 + 2 * 3600;

type Error = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Disabled,
    Fixture,
    Loading,
    Fresh,
    Cached,
    Stale,
    Unavailable,
}

#[derive(Clone, PartialEq, Serialize)]
pub(crate) struct Observation {
    forecast_at_unix: i64,
    temperature_c: f32,
    wind_mps: f32,
    wind_from_deg: Option<f32>,
    precipitation_mm_per_hour: f32,
    symbol_code: String,
}

#[derive(Clone, PartialEq)]
struct ForecastPoint {
    observation: Observation,
    conditions: Conditions,
}

impl ForecastPoint {
    fn from_hour(hour: &Hour) -> Self {
        Self {
            observation: Observation {
                forecast_at_unix: hour.at,
                temperature_c: hour.temperature,
                wind_mps: hour.wind,
                wind_from_deg: hour.wind_from_deg,
                precipitation_mm_per_hour: hour.amount,
                symbol_code: hour.symbol.clone(),
            },
            conditions: hour.conditions(),
        }
    }
}

#[derive(Clone, PartialEq, Serialize)]
struct DailySample {
    forecast_at_unix: i64,
    temperature_c: f32,
    symbol_code: String,
}

impl DailySample {
    fn new(forecast_at_unix: i64, temperature_c: f32, symbol_code: &str) -> Self {
        Self {
            forecast_at_unix,
            temperature_c,
            symbol_code: symbol_code.into(),
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct Update {
    state: State,
    current: Option<ForecastPoint>,
    hourly: Vec<ForecastPoint>,
    daily_samples: Vec<DailySample>,
}

impl Update {
    fn empty(state: State) -> Self {
        Self {
            state,
            current: None,
            hourly: Vec::new(),
            daily_samples: Vec::new(),
        }
    }

    fn selected(&self, at: Option<i64>) -> Option<&ForecastPoint> {
        let at = at?;
        let index = self
            .hourly
            .binary_search_by_key(&at, |p| p.observation.forecast_at_unix)
            .ok()?;
        self.hourly.get(index)
    }
}

#[derive(Serialize)]
pub(crate) struct Status<'a> {
    version: u8,
    source: &'static str,
    state: State,
    latitude: f64,
    longitude: f64,
    weather: Option<&'a Observation>,
    hourly: Vec<&'a Observation>,
    daily_samples: &'a [DailySample],
    theme: serde_json::Value,
    selected_at_unix: Option<i64>,
    updated_at_unix: i64,
}

pub(crate) struct Weather {
    location: (f64, f64),
    source: &'static str,
    current: Update,
    request_stop: Option<mpsc::Sender<()>>,
    updates: Option<Receiver<Update>>,
}

impl Weather {
    /// Call only after the client requests its first frame.
    pub(crate) fn start(options: Options) -> io::Result<Self> {
        let location = options.location;
        let (source, current) = match &options.mode {
            Mode::Offline => ("offline", Update::empty(State::Disabled)),
            Mode::Fixture => ("fixture", fixture(unix_now(), location)),
            Mode::Met(_) => ("met", Update::empty(State::Loading)),
        };
        let mut weather = Self {
            location,
            source,
            current,
            request_stop: None,
            updates: None,
        };
        if let Mode::Met(user_agent) = options.mode {
            let home = env::var_os("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))
                .ok_or_else(|| {
                    io::Error::other("Set XDG_CACHE_HOME or HOME to enable the MET cache")
                })?;
            let (lat, lon) = location;
            let dir = home.join("pixel-weather");
            let key = format!("forecast-{lat:.4}-{lon:.4}");
            let url = format!("{ENDPOINT}?lat={lat:.4}&lon={lon:.4}");
            let (sender, updates) = mpsc::channel();
            let (request_stop, stop) = mpsc::channel();
            std::thread::Builder::new()
                .name("pixel-weather-met".into())
                .spawn(move || {
                    let agent = ureq::Agent::config_builder()
                        .user_agent(user_agent)
                        .https_only(true)
                        .http_status_as_error(false)
                        .timeout_global(Some(Duration::from_secs(6)))
                        .build()
                        .new_agent();
                    let mut cache = read_cache(&dir.join(format!("{key}.json")));
                    let mut verified = false;
                    loop {
                        let now = unix_now();
                        // Publish cached data before a potentially slow network request.
                        if sender.send(cache.snapshot(now, verified)).is_err() {
                            break;
                        }
                        if now >= cache.retry_at.max(cache.expires) {
                            match update(&dir, &key, &agent, &url, &mut cache, now) {
                                Ok(fetched) => verified |= fetched,
                                Err(err) => {
                                    eprintln!("pixel-weather: MET update: {err}");
                                    cache.retry_at = cache.retry_at.max(now + RETRY);
                                }
                            }
                            if sender.send(cache.snapshot(unix_now(), verified)).is_err() {
                                break;
                            }
                        }
                        if stop.recv_timeout(UPDATE) != Err(RecvTimeoutError::Timeout) {
                            break;
                        }
                    }
                })?;
            weather.request_stop = Some(request_stop);
            weather.updates = Some(updates);
        }
        Ok(weather)
    }

    pub(crate) fn current(&mut self, requested: Option<i64>) -> (Sky, Conditions, Option<i64>) {
        if let Some(rx) = &self.updates {
            for update in rx.try_iter() {
                self.current = update;
            }
        }
        let (lat, lon) = self.location;
        let selected = self.current.selected(requested);
        let at = selected.map(|p| p.observation.forecast_at_unix);
        let conditions = selected
            .or(self.current.current.as_ref())
            .map_or_else(Conditions::default, |p| p.conditions);
        (
            Sky::at(at.unwrap_or_else(unix_now) as f64, lat, lon),
            conditions,
            at,
        )
    }

    pub(crate) fn reading(&self, selected: Option<i64>) -> Option<(f32, f32, Option<f32>)> {
        let reading = &self
            .current
            .selected(selected)
            .or(self.current.current.as_ref())?
            .observation;
        Some((
            reading.temperature_c,
            reading.wind_mps,
            reading.wind_from_deg,
        ))
    }

    pub(crate) fn snapshot(&self) -> &Update {
        &self.current
    }

    pub(crate) fn status(&self, selected_at_unix: Option<i64>, theme: PanelTheme) -> Status<'_> {
        let (latitude, longitude) = self.location;
        Status {
            version: 1,
            source: self.source,
            state: self.current.state,
            latitude,
            longitude,
            weather: self.current.current.as_ref().map(|p| &p.observation),
            hourly: self.current.hourly.iter().map(|p| &p.observation).collect(),
            daily_samples: &self.current.daily_samples,
            theme: theme_json(theme),
            selected_at_unix,
            updated_at_unix: unix_now(),
        }
    }
}

impl Drop for Weather {
    fn drop(&mut self) {
        if let Some(tx) = &self.request_stop {
            let _ = tx.send(());
        }
    }
}

fn theme_json(t: PanelTheme) -> serde_json::Value {
    let hex = |[r, g, b]: Rgb| format!("#{r:02X}{g:02X}{b:02X}");
    serde_json::json!({
        "surface": hex(t.surface), "raised": hex(t.raised), "foreground": hex(t.foreground),
        "muted": hex(t.muted), "temperature": hex(t.temperature),
        "precipitation": hex(t.precipitation), "selection": hex(t.selection), "divider": hex(t.divider),
    })
}

fn fixture(now: i64, location: (f64, f64)) -> Update {
    let start = now.div_euclid(3600) * 3600;
    // Leave one clear hour near sunset so the test panel can show the warm palette.
    let sunset = (2..=24)
        .filter_map(|i| {
            let sky = Sky::at((start + i as i64 * 3600) as f64, location.0, location.1);
            (sky.sun_hour_angle > 0.0 && (-3.0..=8.0).contains(&sky.sun_elevation))
                .then_some((i, (sky.sun_elevation - 1.5).abs()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i);
    let temps = [
        4, 4, 3, 3, 4, 5, 6, 7, 8, 8, 9, 8, 7, 6, 5, 4, 3, 2, 2, 1, 0, -1, -1, 0, 1,
    ];
    let hourly: Vec<_> = temps
        .into_iter()
        .enumerate()
        .map(|(i, temperature)| {
            let (symbol, amount, cloud, wind) = match i {
                _ if Some(i) == sunset => ("clearsky_day", 0.0, 0.0, 4.2),
                0 => ("rain", 2.4, 94.0, 7.3),
                1 => ("heavyrain", 3.1, 100.0, 10.5),
                2..=4 => ("lightrain", (5 - i) as f32 * 0.3, 92.0, 8.2),
                5..=7 => ("cloudy", 0.0, 81.0, 5.6),
                8..=13 => ("fair_day", 0.0, 22.0, 4.1),
                14..=17 => ("partlycloudy_day", 0.0, 48.0, 6.7),
                18..=20 => ("sleet", (21 - i) as f32 * 0.5, 97.0, 9.4),
                _ => ("lightsnow", 0.4, 78.0, 3.2),
            };
            ForecastPoint::from_hour(&Hour {
                at: start + i as i64 * 3600,
                cloud,
                wind,
                wind_from_deg: Some(((245 + 9 * i) % 360) as f32),
                temperature: temperature as f32,
                amount,
                symbol: symbol.into(),
            })
        })
        .collect();
    let mut daily_samples: Vec<_> = hourly
        .iter()
        .map(|p| {
            let o = &p.observation;
            DailySample::new(o.forecast_at_unix, o.temperature_c, &o.symbol_code)
        })
        .collect();
    const SIX_HOURS: i64 = 6 * 3600;
    let next_sample = ((start + 24 * 3600).div_euclid(SIX_HOURS) + 1) * SIX_HOURS;
    let profiles = [
        (-1.0, "snow"),
        (1.0, "partlycloudy_day"),
        (-4.0, "clearsky_day"),
        (0.0, "cloudy"),
        (2.0, "lightrain"),
        (-1.0, "fog"),
        (-3.0, "sleet"),
        (-2.0, "snow"),
    ];
    for at in (next_sample..=now + DAILY_WINDOW).step_by(SIX_HOURS as usize) {
        let day = (at.div_euclid(86400) - start.div_euclid(86400) - 1).clamp(0, 7) as usize;
        let period = at.rem_euclid(86400) as usize / SIX_HOURS as usize;
        let (low, symbol) = profiles[day];
        daily_samples.push(DailySample::new(
            at,
            low + [0.0, 1.0, 4.0, 2.0][period],
            symbol,
        ));
    }
    Update {
        state: State::Fixture,
        current: hourly.first().cloned(),
        hourly,
        daily_samples,
    }
}

#[derive(Default, Deserialize, Serialize)]
struct Cache {
    expires: i64,
    retry_at: i64,
    last_modified: Option<String>,
    hours: Vec<Hour>,
}

#[derive(Deserialize, Serialize)]
struct Hour {
    at: i64,
    cloud: f32,
    wind: f32,
    #[serde(default)] // Continue to respect Expires on caches from earlier versions.
    wind_from_deg: Option<f32>,
    temperature: f32,
    amount: f32,
    symbol: String,
}

impl Cache {
    fn snapshot(&self, now: i64, verified: bool) -> Update {
        let hour = self.current(now);
        let state = match hour {
            Some(_) if now >= self.expires => State::Stale,
            Some(_) if verified => State::Fresh,
            Some(_) => State::Cached,
            None if verified || now < self.retry_at.max(self.expires) => State::Unavailable,
            None => State::Loading,
        };
        let start = hour.map_or(now, |h| h.at);
        let (hourly, daily_samples) = if self.within_stale_limit(now) {
            let begin = self.hours.partition_point(|h| h.at < start);
            let hour_end = self.hours.partition_point(|h| h.at <= now + 24 * 3600);
            let day_end = self.hours.partition_point(|h| h.at <= now + DAILY_WINDOW);
            (
                self.hours[begin..hour_end]
                    .iter()
                    .map(ForecastPoint::from_hour)
                    .collect(),
                self.hours[begin..day_end]
                    .iter()
                    .map(|h| DailySample::new(h.at, h.temperature, &h.symbol))
                    .collect(),
            )
        } else {
            (Vec::new(), Vec::new())
        };
        Update {
            state,
            current: hour.map(ForecastPoint::from_hour),
            hourly,
            daily_samples,
        }
    }

    fn within_stale_limit(&self, now: i64) -> bool {
        now <= self.expires.saturating_add(MAX_STALE)
    }

    fn current(&self, now: i64) -> Option<&Hour> {
        if !self.within_stale_limit(now) {
            return None;
        }
        let i = self.hours.partition_point(|hour| hour.at <= now);
        let hour = self.hours.get(i.saturating_sub(1))?;
        (-3600..6 * 3600)
            .contains(&now.saturating_sub(hour.at))
            .then_some(hour)
    }
}

impl Hour {
    fn conditions(&self) -> Conditions {
        let name = &self.symbol;
        let precipitation = if name.contains("sleet") {
            Precipitation::Sleet
        } else if name.contains("snow") {
            Precipitation::Snow
        } else if name.contains("rain") {
            Precipitation::Rain
        } else if self.amount > 0.02 {
            match self.temperature {
                t if t < -0.75 => Precipitation::Snow,
                t if t < 1.0 => Precipitation::Sleet,
                _ => Precipitation::Rain,
            }
        } else {
            Precipitation::None
        };
        let thunder = name.contains("thunder");
        let wind = self.wind.clamp(0.0, 60.0);
        let min_intensity: f32 = if name.contains("heavy") {
            0.82
        } else if name.contains("light") {
            0.16
        } else if precipitation != Precipitation::None {
            0.43
        } else {
            0.0
        };
        Conditions {
            cloud: (self.cloud / 100.0).clamp(0.0, 1.0),
            wind,
            precipitation,
            intensity: min_intensity.max((self.amount / 4.0).sqrt()).min(1.0),
            fog: name.split('_').next() == Some("fog"),
            thunder,
        }
    }
}

#[derive(Deserialize)]
struct Forecast {
    properties: Properties,
}
#[derive(Deserialize)]
struct Properties {
    timeseries: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    time: String,
    data: EntryData,
}
#[derive(Deserialize)]
struct EntryData {
    instant: InstantData,
    next_1_hours: Option<Period>,
    next_6_hours: Option<Period>,
    next_12_hours: Option<Period>,
}
#[derive(Deserialize)]
struct InstantData {
    details: Details,
}
#[derive(Deserialize)]
struct Details {
    air_temperature: f32,
    cloud_area_fraction: f32,
    wind_speed: f32,
    wind_from_direction: Option<f32>,
}
#[derive(Deserialize)]
struct Period {
    summary: Option<Summary>,
    details: Option<PeriodDetails>,
}
#[derive(Deserialize)]
struct Summary {
    symbol_code: String,
}
#[derive(Deserialize)]
struct PeriodDetails {
    precipitation_amount: Option<f32>,
}

fn normalize(body: &[u8]) -> Result<Vec<Hour>, Error> {
    let raw: Forecast = serde_json::from_slice(body)?;
    let mut hours = Vec::new();
    for entry in raw.properties.timeseries {
        let at = chrono::DateTime::parse_from_rfc3339(&entry.time)?.timestamp();
        let data = entry.data;
        let periods = [data.next_1_hours, data.next_6_hours, data.next_12_hours];
        let symbol = periods
            .iter()
            .flatten()
            .find_map(|p| p.summary.as_ref())
            .map(|s| s.symbol_code.clone())
            .unwrap_or_default();
        let amount = periods
            .iter()
            .zip([1.0, 6.0, 12.0])
            .find_map(|(p, span)| Some(p.as_ref()?.details.as_ref()?.precipitation_amount? / span))
            .unwrap_or(0.0)
            .max(0.0);
        let d = data.instant.details;
        hours.push(Hour {
            at,
            cloud: d.cloud_area_fraction,
            wind: d.wind_speed,
            wind_from_deg: d
                .wind_from_direction
                .filter(|v| (0.0..=360.0).contains(v))
                .map(|v| v.rem_euclid(360.0)),
            temperature: d.air_temperature,
            amount,
            symbol,
        });
    }
    if hours.is_empty() {
        return Err("empty MET forecast".into());
    }
    hours.sort_unstable_by_key(|h| h.at);
    hours.dedup_by_key(|h| h.at);
    Ok(hours)
}

fn epoch(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub(crate) fn unix_now() -> i64 {
    epoch(SystemTime::now())
}

fn read_cache(path: &Path) -> Cache {
    File::open(path)
        .ok()
        .and_then(|file| serde_json::from_reader(BufReader::new(file.take(BODY_LIMIT))).ok())
        .unwrap_or_default()
}

fn update(
    dir: &Path,
    key: &str,
    agent: &ureq::Agent,
    url: &str,
    cache: &mut Cache,
    now: i64,
) -> Result<bool, Error> {
    fs::create_dir_all(dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(format!("{key}.lock")))?;
    // SAFETY: the live fd remains locked until the File is dropped.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::WouldBlock {
            return Ok(false);
        }
        return Err(err.into());
    }
    let path = dir.join(format!("{key}.json"));
    *cache = read_cache(&path);
    if now < cache.retry_at.max(cache.expires) {
        return Ok(false);
    }
    // Persist a cooldown before going online. Closing the panel while the
    // response is in flight must not immediately trigger the same request again.
    cache.retry_at = now + 60;
    write_cache(&path, cache)?;
    let result = fetch(agent, url, cache, now);
    if result.is_err() {
        cache.retry_at = cache.retry_at.max(now + RETRY);
    }
    write_cache(&path, cache)?;
    result.map(|()| true)
}

fn write_cache(path: &Path, cache: &Cache) -> Result<(), Error> {
    let tmp = path.with_extension("tmp");
    let mut file = BufWriter::new(File::create(&tmp)?);
    serde_json::to_writer(&mut file, cache)?;
    file.flush()?;
    drop(file);
    fs::rename(tmp, path)?;
    Ok(())
}

fn fetch(agent: &ureq::Agent, url: &str, cache: &mut Cache, now: i64) -> Result<(), Error> {
    let mut request = agent.get(url);
    if let Some(value) = &cache.last_modified
        && httpdate::parse_http_date(value).is_ok_and(|time| epoch(time) <= now)
    {
        request = request.header("If-Modified-Since", value);
    }
    let mut response = request.call()?;
    let headers = response.headers();
    let header = |name| headers.get(name).and_then(|v| v.to_str().ok());
    let date = |name| {
        header(name)
            .and_then(|v| httpdate::parse_http_date(v).ok())
            .map(epoch)
    };
    let expiry = date("Expires");
    let max_age = header("Cache-Control")
        .into_iter()
        .flat_map(|v| v.split(','))
        .filter_map(|v| {
            v.trim()
                .strip_prefix("max-age=")?
                .trim_matches('"')
                .parse::<i64>()
                .ok()
        })
        .max()
        .map(|age| date("Date").unwrap_or(now).saturating_add(age));
    let expires = expiry
        .into_iter()
        .chain(max_age)
        .max()
        .unwrap_or(now + DEFAULT_CACHE_TIME);
    let last_modified = header("Last-Modified")
        .filter(|_| date("Last-Modified").is_some_and(|at| at <= now))
        .map(String::from);
    let retry_after = header("Retry-After")
        .and_then(|value| value.parse::<i64>().ok())
        .map(|delta| now.saturating_add(delta))
        .or_else(|| date("Retry-After"));
    // Respect cache headers even when a response was truncated or unusable.
    cache.retry_at = expiry
        .into_iter()
        .chain(max_age)
        .chain(retry_after)
        .max()
        .unwrap_or(now);
    match response.status().as_u16() {
        304 if !cache.hours.is_empty() => {
            cache.expires = expires;
            if last_modified.is_some() {
                cache.last_modified = last_modified;
            }
        }
        200 | 203 => {
            if response.status().as_u16() == 203 {
                eprintln!(
                    "pixel-weather: MET Locationforecast returned 203 (check product documentation)"
                );
            }
            let body = response
                .body_mut()
                .with_config()
                .limit(BODY_LIMIT)
                .read_to_vec()?;
            cache.hours = normalize(&body)?;
            cache.expires = expires;
            cache.last_modified = last_modified;
        }
        status => {
            let minimum = match status {
                429 => 3600,
                400 | 401 | 403 => 86400,
                _ => RETRY,
            };
            cache.retry_at = cache.retry_at.max(now + minimum);
            return Err(format!("HTTP {status}").into());
        }
    }
    cache.retry_at = cache.retry_at.max(now + 60);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;
    use std::net::TcpListener;

    const DATE: &str = "Wed, 01 Jan 2025 00:00:00 GMT";
    const BODY: &str = r#"{"properties":{"timeseries":[
      {"time":"2025-01-01T00:00:00Z","data":{"instant":{"details":{
        "air_temperature":2,"cloud_area_fraction":99,"wind_speed":26,"wind_from_direction":315}},
        "next_1_hours":{"summary":{"symbol_code":"heavyrainshowersandthunder_night"},
                        "details":{"precipitation_amount":3.7}}}},
      {"time":"2025-01-01T06:00:00Z","data":{"instant":{"details":{
        "air_temperature":0,"cloud_area_fraction":74,"wind_speed":2}},
        "next_6_hours":{"summary":{"symbol_code":"lightsleet"},
                        "details":{"precipitation_amount":3}}}}
    ]}}"#;

    #[test]
    fn normalizes_weather_and_falls_back_to_coarser_intervals() {
        let hours = normalize(BODY.as_bytes()).unwrap();
        let first = hours[0].conditions();
        assert_eq!(hours[0].wind_from_deg, Some(315.0));
        assert_eq!(hours[1].wind_from_deg, None);
        let old: Hour = serde_json::from_str(r#"{"at":1735689600,"cloud":99,"wind":26,"temperature":2,"amount":3.7,"symbol":"rain"}"#).unwrap();
        assert_eq!(old.wind_from_deg, None);
        assert_eq!(first.precipitation, Precipitation::Rain);
        assert!(first.thunder && first.intensity > 0.9 && first.wind == 26.0);
        assert_eq!(hours[1].amount, 0.5);
        assert_eq!(hours[1].conditions().precipitation, Precipitation::Sleet);
        let mut fallback = Hour {
            symbol: String::new(),
            temperature: -4.0,
            ..hours[1]
        };
        assert_eq!(fallback.conditions().precipitation, Precipitation::Snow);
        fallback.amount = 0.0;
        fallback.symbol = "fog".into();
        assert!(fallback.conditions().fog);
        assert_eq!(fallback.conditions().precipitation, Precipitation::None);
    }

    #[test]
    fn weekly_samples_keep_the_real_times_and_do_not_extend_the_hour_picker() {
        let now = 1_750_507_200;
        let offsets = [
            -7200,
            0,
            6 * 3600,
            3 * 86400,
            DAILY_WINDOW,
            DAILY_WINDOW + 3600,
        ];
        let cache = Cache {
            expires: now + 3600,
            hours: offsets
                .into_iter()
                .map(|offset| Hour {
                    at: now + offset,
                    cloud: 82.0,
                    wind: 3.0,
                    wind_from_deg: None,
                    temperature: 4.2,
                    amount: 0.0,
                    symbol: "cloudy".into(),
                })
                .collect(),
            ..Cache::default()
        };
        let update = cache.snapshot(now, false);
        assert_eq!(update.hourly.len(), 2);
        assert!(update.selected(Some(now + 3 * 86400)).is_none());
        let times: Vec<_> = update
            .daily_samples
            .iter()
            .map(|p| p.forecast_at_unix - now)
            .collect();
        assert_eq!(times, [0, 6 * 3600, 3 * 86400, DAILY_WINDOW]);
        assert_eq!(update.daily_samples[2].symbol_code, "cloudy");
        assert!(
            cache
                .snapshot(now + 3600 + MAX_STALE + 1, false)
                .daily_samples
                .is_empty()
        );
    }

    #[test]
    fn local_http_respects_expiry_conditional_get_and_retry_after() {
        let start = epoch(httpdate::parse_http_date(DATE).unwrap());
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/forecast", server.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            for i in 0..3 {
                let (mut client, _) = server.accept().unwrap();
                client
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(&client);
                let mut request = String::new();
                while !request.ends_with("\r\n\r\n") {
                    assert!(reader.read_line(&mut request).unwrap() > 0);
                }
                assert!(request.contains("Pixel-Weather-Test"));
                assert_eq!(
                    request.to_ascii_lowercase().contains("if-modified-since: "),
                    i > 0
                );
                if i > 0 {
                    assert!(request.contains(DATE));
                }
                let (status, body) = [
                    ("200 OK", BODY),
                    ("304 Not Modified", ""),
                    ("503 Service Unavailable", ""),
                ][i];
                let expires = httpdate::fmt_http_date(
                    UNIX_EPOCH + Duration::from_secs(start as u64 + 600 * (i as u64 + 1)),
                );
                write!(client, "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\nExpires: {expires}\r\nLast-Modified: {DATE}\r\nRetry-After: {}\r\n\r\n{body}",
                    body.len(), if i == 2 { 3600 } else { 0 }).unwrap();
            }
        });
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .http_status_as_error(false)
            .user_agent("Pixel-Weather-Test")
            .timeout_global(Some(Duration::from_secs(2)))
            .build()
            .new_agent();
        let dir = env::temp_dir().join(format!("pixel-weather-cache-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        struct Clean(PathBuf);
        impl Drop for Clean {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _clean = Clean(dir.clone());
        let mut cache = Cache::default();
        let key = "forecast-63.4305-10.3951";
        for offset in [0, 60, 600] {
            update(&dir, key, &agent, &url, &mut cache, start + offset).unwrap();
            assert_eq!(cache.expires, start + if offset < 600 { 600 } else { 1200 });
            assert!(cache.current(start + offset).unwrap().conditions().thunder);
        }
        assert!(update(&dir, key, &agent, &url, &mut cache, start + 1200).is_err());
        assert!(cache.current(start + 1200).unwrap().conditions().thunder);
        assert_eq!(cache.retry_at, start + 4800);
        let timeline = cache.snapshot(start + 1200, false);
        assert_eq!(
            timeline.hourly.len(),
            2,
            "do not invent hourly data in the 6-hour gap"
        );
        assert!(timeline.selected(Some(start + 3600)).is_none());
        assert_eq!(
            timeline
                .selected(Some(start + 6 * 3600))
                .unwrap()
                .observation
                .symbol_code,
            "lightsleet"
        );
        update(&dir, key, &agent, &url, &mut cache, start + 1600).unwrap();
        assert!(cache.current(start + 1200 + MAX_STALE + 1).is_none());
        thread.join().unwrap();
    }
}
