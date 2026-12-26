//! Linux adapter for MET Locationforecast. No network I/O on the frame thread.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pixel_weather::weather::{Conditions, Precipitation, Sky};
use pixel_weather::{GroundInterval, GroundState, PanelTheme, Rgb};
use serde::{Deserialize, Serialize};

use crate::options::{Mode, Options};

const ENDPOINT: &str = "https://api.met.no/weatherapi/locationforecast/2.0/compact";
const UPDATE: Duration = Duration::from_secs(30);
const BODY_LIMIT: u64 = 512 * 1024;
const RETRY: i64 = 15 * 60;
const NETWORK_RETRY: i64 = 60;
const DEFAULT_CACHE_TIME: i64 = 30 * 60;
const MAX_CACHE_TTL: i64 = 24 * 3600;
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
    ground: GroundState,
    revision: Option<GroundState>,
    current: Option<ForecastPoint>,
    hourly: Vec<ForecastPoint>,
    daily_samples: Vec<DailySample>,
}

impl Update {
    fn empty(state: State) -> Self {
        Self {
            state,
            ground: GroundState::default(),
            revision: None,
            current: None,
            hourly: Vec::new(),
            daily_samples: Vec::new(),
        }
    }

    // Always start from the same checkpoint, even after previewing a later hour.
    fn ground_at(&self, at: i64) -> GroundState {
        let intervals = self.hourly.iter().map(|point| {
            let o = &point.observation;
            GroundInterval {
                start_unix: o.forecast_at_unix,
                end_unix: o.forecast_at_unix.saturating_add(3600),
                temperature_c: o.temperature_c,
                precipitation: point.conditions.precipitation,
                mm_per_hour: o.precipitation_mm_per_hour,
            }
        });
        let base = self
            .revision
            .filter(|g| g.at_unix() <= at)
            .unwrap_or(self.ground);
        base.at(at, intervals).unwrap_or(base)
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
    scene_id: &'static str,
    source: &'static str,
    state: State,
    latitude: Option<f64>,
    longitude: Option<f64>,
    weather: Option<&'a Observation>,
    hourly: Vec<&'a Observation>,
    daily_samples: &'a [DailySample],
    theme: serde_json::Value,
    selected_at_unix: Option<i64>,
    updated_at_unix: i64,
}

pub(crate) struct Weather {
    location: Option<(f64, f64)>,
    source: &'static str,
    current: Update,
    request_stop: Option<mpsc::Sender<()>>,
    updates: Option<Receiver<Update>>,
    write_guard: Option<Arc<Mutex<()>>>,
}

impl Weather {
    /// Call only after the client requests its first frame.
    pub(crate) fn start(options: Options) -> io::Result<Self> {
        let location = options.location;
        let (source, current) = match &options.mode {
            Mode::Offline => ("offline", Update::empty(State::Disabled)),
            Mode::Fixture => ("fixture", fixture(unix_now(), location)),
            Mode::Met(_) if location.is_none() => ("met", Update::empty(State::Unavailable)),
            Mode::Met(_) => ("met", Update::empty(State::Loading)),
        };
        let mut weather = Self {
            location,
            source,
            current,
            request_stop: None,
            updates: None,
            write_guard: None,
        };
        if let (Mode::Met(user_agent), Some((lat, lon))) = (options.mode, location) {
            let home = env::var_os("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))
                .ok_or_else(|| {
                    io::Error::other("Set XDG_CACHE_HOME or HOME to enable the MET cache")
                })?;
            let dir = home.join("pixel-weather");
            let key = format!("forecast-{lat:.4}-{lon:.4}");
            let url = format!("{ENDPOINT}?lat={lat:.4}&lon={lon:.4}");
            let now = unix_now();
            // Load any cached forecast before the first frame so reopening does not flash clear sky.
            let mut cache = read_cache(&dir.join(format!("{key}.json")), now);
            weather.current = cache.snapshot(now, false);
            let write_guard = Arc::new(Mutex::new(()));
            let worker_guard = Arc::clone(&write_guard);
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
                    let mut verified = false;
                    let mut first = true;
                    loop {
                        let now = unix_now();
                        // Publish cached data before a potentially slow network request.
                        if !first && sender.send(cache.snapshot(now, verified)).is_err() {
                            break;
                        }
                        first = false;
                        if now >= cache.retry_at.max(cache.expires) {
                            match update(
                                &dir,
                                &key,
                                &agent,
                                &url,
                                &mut cache,
                                now,
                                Some(&worker_guard),
                            ) {
                                Ok(fetched) => verified |= fetched,
                                Err(err) => {
                                    eprintln!("pixel-weather: MET update: {err}");
                                    cache.retry_at = cache.retry_at.max(now + NETWORK_RETRY);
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
            weather.write_guard = Some(write_guard);
        }
        Ok(weather)
    }

    pub(crate) fn current(
        &mut self,
        requested: Option<i64>,
    ) -> (Option<Sky>, Conditions, GroundState, Option<i64>) {
        if let Some(rx) = &self.updates {
            for update in rx.try_iter() {
                self.current = update;
            }
        }
        let selected = self.current.selected(requested);
        let at = selected.map(|p| p.observation.forecast_at_unix);
        let conditions = selected
            .or(self.current.current.as_ref())
            .map_or_else(Conditions::default, |p| p.conditions);
        let instant = at.unwrap_or_else(unix_now);
        (
            self.location
                .map(|(lat, lon)| Sky::at(instant as f64, lat, lon)),
            conditions,
            self.current.ground_at(instant),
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

    pub(crate) fn status(
        &self,
        scene_id: &'static str,
        selected_at_unix: Option<i64>,
        theme: PanelTheme,
    ) -> Status<'_> {
        Status {
            version: 1,
            scene_id,
            source: self.source,
            state: self.current.state,
            latitude: self.location.map(|(lat, _)| lat),
            longitude: self.location.map(|(_, lon)| lon),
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
        // Wait for any in-progress local cache write to finish without blocking on network I/O.
        if let Some(guard) = &self.write_guard {
            drop(guard.lock());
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

fn fixture(now: i64, location: Option<(f64, f64)>) -> Update {
    let start = now.div_euclid(3600) * 3600;
    // Leave one clear hour near sunset so the test panel can show the warm palette.
    let sunset = location.map_or(Some(12), |(lat, lon)| {
        (2..=24)
            .filter_map(|i| {
                let sky = Sky::at((start + i as i64 * 3600) as f64, lat, lon);
                (sky.sun_hour_angle > 0.0 && (-3.0..=8.0).contains(&sky.sun_elevation))
                    .then_some((i, (sky.sun_elevation - 1.5).abs()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    });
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
        ground: GroundState::new(start, 0.),
        revision: None,
        current: hourly.first().cloned(),
        hourly,
        daily_samples,
    }
}

#[derive(Default, Deserialize, Serialize)]
struct Cache {
    // Water equivalent at the start of hours[0], scoped to this location's cache.
    #[serde(default)]
    snow_mm: f64,
    // A forecast revision can replace snow with clear skies mid-hour. Keep
    // what already fell, while retaining the hour-start state for the picker.
    #[serde(default)]
    revision: Option<(i64, f64)>,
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
    fn ground_at(&self, at: i64) -> GroundState {
        let Some(first) = self.hours.first() else {
            return GroundState::new(at, 0.);
        };
        let base = self
            .revision
            .filter(|(t, _)| *t >= first.at && *t <= at)
            .map_or_else(
                || GroundState::new(first.at, self.snow_mm),
                |(t, mm)| GroundState::new(t, mm),
            );
        let intervals = self
            .hours
            .iter()
            .take_while(|h| h.at < at)
            .map(|h| GroundInterval {
                start_unix: h.at,
                end_unix: h.at.saturating_add(3600),
                temperature_c: h.temperature,
                precipitation: h.conditions().precipitation,
                mm_per_hour: h.amount,
            });
        base.at(at, intervals).unwrap_or(base)
    }

    fn replace_hours(&mut self, hours: Vec<Hour>, now: i64) {
        // Only actual forecast refreshes advance persisted snow, never previews.
        let (initial, revision) = match (self.hours.first(), hours.first()) {
            (Some(old), Some(new)) if new.at >= old.at && self.within_stale_limit(now) => {
                let initial = self.ground_at(new.at.min(now)).snow_mm();
                let revision = (now > new.at).then(|| (now, self.ground_at(now).snow_mm()));
                (initial, revision)
            }
            _ => (0., None),
        };
        self.snow_mm = initial;
        self.revision = revision;
        self.hours = hours;
    }

    fn clamp_timestamps(&mut self, now: i64) {
        let cap = now.saturating_add(MAX_CACHE_TTL);
        if self.expires > cap {
            self.expires = now;
        }
        if self.retry_at > cap {
            self.retry_at = now;
        }
    }

    fn snapshot(&self, now: i64, verified: bool) -> Update {
        let hour = self.current(now);
        let state = match hour {
            Some(_) if now >= self.expires => State::Stale,
            Some(_) if verified => State::Fresh,
            Some(_) => State::Cached,
            None if verified || now < self.retry_at.max(self.expires) => State::Unavailable,
            None => State::Loading,
        };
        let (hourly, daily_samples) = if let Some(h) = hour
            && self.within_stale_limit(now)
        {
            let begin = self.hours.partition_point(|p| p.at < h.at);
            let hour_end = self
                .hours
                .partition_point(|p| p.at <= now.saturating_add(24 * 3600));
            let day_end = self
                .hours
                .partition_point(|p| p.at <= now.saturating_add(DAILY_WINDOW));
            (
                self.hours[begin..hour_end.max(begin)]
                    .iter()
                    .map(ForecastPoint::from_hour)
                    .collect(),
                self.hours[begin..day_end.max(begin)]
                    .iter()
                    .map(|p| DailySample::new(p.at, p.temperature, &p.symbol))
                    .collect(),
            )
        } else {
            (Vec::new(), Vec::new())
        };
        Update {
            state,
            ground: hour.map_or_else(GroundState::default, |h| self.ground_at(h.at)),
            revision: hour.and_then(|h| {
                self.revision
                    .filter(|(t, _)| *t > h.at && *t <= now)
                    .map(|(t, mm)| GroundState::new(t, mm))
            }),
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
            frozen: self.temperature <= -4.0,
            chilly: self.temperature <= 6.0,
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
    air_temperature: Option<f32>,
    cloud_area_fraction: Option<f32>,
    wind_speed: Option<f32>,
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
        let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&entry.time) else {
            continue;
        };
        let data = entry.data;
        let d = data.instant.details;
        let (Some(temperature), Some(cloud), Some(wind)) =
            (d.air_temperature, d.cloud_area_fraction, d.wind_speed)
        else {
            continue;
        };
        if !temperature.is_finite() || !cloud.is_finite() || !wind.is_finite() {
            continue;
        }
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
            .find_map(|(p, span)| {
                let raw = p.as_ref()?.details.as_ref()?.precipitation_amount?;
                raw.is_finite().then_some(raw / span)
            })
            .unwrap_or(0.0)
            .max(0.0);
        hours.push(Hour {
            at: dt.timestamp(),
            cloud,
            wind,
            wind_from_deg: d
                .wind_from_direction
                .filter(|v| v.is_finite() && (0.0..=360.0).contains(v))
                .map(|v| v.rem_euclid(360.0)),
            temperature,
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

fn read_cache(path: &Path, now: i64) -> Cache {
    let mut cache: Cache = File::open(path)
        .ok()
        .and_then(|file| serde_json::from_reader(BufReader::new(file.take(BODY_LIMIT))).ok())
        .unwrap_or_default();
    cache.clamp_timestamps(now);
    cache
}

enum FetchError {
    Network(Error),
    Http(Error),
}

impl From<FetchError> for Error {
    fn from(err: FetchError) -> Self {
        match err {
            FetchError::Network(err) | FetchError::Http(err) => err,
        }
    }
}

fn update(
    dir: &Path,
    key: &str,
    agent: &ureq::Agent,
    url: &str,
    cache: &mut Cache,
    now: i64,
    write_guard: Option<&Mutex<()>>,
) -> Result<bool, Error> {
    fs::create_dir_all(dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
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
    *cache = read_cache(&path, now);
    if now < cache.retry_at.max(cache.expires) {
        return Ok(false);
    }
    // Persist a cooldown before going online. Closing the panel while the
    // response is in flight must not immediately trigger the same request again.
    cache.retry_at = now + NETWORK_RETRY;
    write_cache(&path, cache, write_guard)?;
    let result = fetch(agent, url, cache, now);
    match &result {
        Ok(()) => {}
        Err(FetchError::Network(_)) => {
            cache.retry_at = cache.retry_at.max(now + NETWORK_RETRY);
        }
        Err(FetchError::Http(_)) => {
            cache.retry_at = cache.retry_at.max(now + RETRY);
        }
    }
    cache.clamp_timestamps(now);
    write_cache(&path, cache, write_guard)?;
    result.map(|()| true).map_err(Into::into)
}

fn write_cache(path: &Path, cache: &Cache, guard: Option<&Mutex<()>>) -> Result<(), Error> {
    let _locked = guard.map(|m| m.lock());
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".tmp.{}", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| -> Result<(), Error> {
        let mut writer = BufWriter::new(file);
        serde_json::to_writer(&mut writer, cache)?;
        writer.flush()?;
        drop(writer);
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn fetch(agent: &ureq::Agent, url: &str, cache: &mut Cache, now: i64) -> Result<(), FetchError> {
    let mut request = agent.get(url);
    if let Some(value) = &cache.last_modified
        && httpdate::parse_http_date(value).is_ok_and(|time| epoch(time) <= now)
    {
        request = request.header("If-Modified-Since", value);
    }
    let mut response = request
        .call()
        .map_err(|err| FetchError::Network(err.into()))?;
    let headers = response.headers();
    let header = |name| headers.get(name).and_then(|v| v.to_str().ok());
    let date = |name| {
        header(name)
            .and_then(|v| httpdate::parse_http_date(v).ok())
            .map(epoch)
    };
    let mut no_cache = false;
    let mut max_age = None;
    if let Some(cc) = header("Cache-Control") {
        for directive in cc.split(',') {
            let trimmed = directive.trim();
            let lower = trimmed.to_ascii_lowercase();
            if lower == "no-store" || lower == "no-cache" {
                no_cache = true;
            } else if let Some(raw) = lower.strip_prefix("max-age=")
                && let Ok(age) = raw.trim_matches('"').parse::<i64>()
                && age >= 0
            {
                let candidate = date("Date").unwrap_or(now).saturating_add(age);
                max_age = Some(max_age.map_or(candidate, |prev: i64| prev.max(candidate)));
            }
        }
    }
    let expiry = (!no_cache).then(|| date("Expires")).flatten();
    if no_cache {
        max_age = None;
    }
    let cap = now.saturating_add(MAX_CACHE_TTL);
    let expires = expiry
        .into_iter()
        .chain(max_age)
        .max()
        .unwrap_or(now + DEFAULT_CACHE_TIME)
        .clamp(now + NETWORK_RETRY, cap);
    let last_modified = header("Last-Modified")
        .filter(|_| date("Last-Modified").is_some_and(|at| at <= now))
        .map(String::from);
    let retry_after = header("Retry-After")
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|&delta| delta >= 0)
        .map(|delta| now.saturating_add(delta))
        .or_else(|| date("Retry-After"));
    // Respect cache headers even when a response was truncated or unusable.
    cache.retry_at = expiry
        .into_iter()
        .chain(max_age)
        .chain(retry_after)
        .max()
        .unwrap_or(now)
        .min(cap);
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
                .read_to_vec()
                .map_err(|err| FetchError::Http(err.into()))?;
            cache.replace_hours(normalize(&body).map_err(FetchError::Http)?, now);
            cache.expires = expires;
            cache.last_modified = last_modified;
        }
        status => {
            let minimum = match status {
                429 => 3600,
                400 | 401 | 403 => MAX_CACHE_TTL,
                _ => RETRY,
            };
            cache.retry_at = cache.retry_at.max(now + minimum).min(cap);
            return Err(FetchError::Http(format!("HTTP {status}").into()));
        }
    }
    cache.retry_at = cache.retry_at.max(now + NETWORK_RETRY).min(cap);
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
        assert!(fallback.conditions().frozen);
        fallback.temperature = -1.0;
        assert!(!fallback.conditions().frozen);
        fallback.amount = 0.0;
        fallback.symbol = "fog".into();
        assert!(fallback.conditions().fog);
        assert_eq!(fallback.conditions().precipitation, Precipitation::None);
    }

    #[test]
    fn ground_uses_elapsed_hours_not_the_order_of_preview_requests() {
        let point = |at, temperature, symbol: &str, amount| Hour {
            at,
            temperature,
            symbol: symbol.into(),
            amount,
            cloud: 0.,
            wind: 0.,
            wind_from_deg: None,
        };
        let clear = || {
            vec![
                point(3600, -6., "clearsky_day", 0.),
                point(7200, 4., "fair_day", 0.),
                point(10800, 4., "fair_day", 0.),
            ]
        };
        let mut cache = Cache {
            expires: 86400,
            hours: vec![point(0, -3., "snow", 2.)],
            ..Cache::default()
        };
        cache.hours.extend(clear());
        let update = cache.snapshot(1800, true);
        for (at, mm) in [
            (10800, 1.4),
            (3600, 2.),
            (0, 0.),
            (7200, 2.),
            (10800, 1.4),
            (1800, 1.),
        ] {
            assert!((update.ground_at(at).snow_mm() - mm).abs() < 1e-6);
        }
        // A newer forecast for this same hour must not retrospectively
        // erase the first half hour of snowfall or count it a second time.
        let mut partial = Cache {
            expires: 86400,
            hours: vec![point(0, -3., "snow", 2.)],
            ..Cache::default()
        };
        partial.replace_hours(vec![point(0, -3., "fair_day", 0.)], 1800);
        let revised = partial.snapshot(1900, true);
        assert_eq!(revised.ground_at(0).snow_mm(), 0.);
        assert_eq!(revised.ground_at(2500).snow_mm(), 1.);
        partial.replace_hours(clear(), 3600);
        assert_eq!(partial.ground_at(3600).snow_mm(), 1.);

        cache.replace_hours(clear(), 3700);
        cache.replace_hours(clear(), 3900);
        let restored: Cache = serde_json::from_slice(&serde_json::to_vec(&cache).unwrap()).unwrap();
        let update = restored.snapshot(4000, false);
        assert_eq!(update.ground_at(4000).snow_mm(), 2.);
        assert!((update.ground_at(10800).snow_mm() - 1.4).abs() < 1e-6);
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
            update(&dir, key, &agent, &url, &mut cache, start + offset, None).unwrap();
            assert_eq!(cache.expires, start + if offset < 600 { 600 } else { 1200 });
            assert!(cache.current(start + offset).unwrap().conditions().thunder);
        }
        assert!(update(&dir, key, &agent, &url, &mut cache, start + 1200, None).is_err());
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
        update(&dir, key, &agent, &url, &mut cache, start + 1600, None).unwrap();
        assert!(cache.current(start + 1200 + MAX_STALE + 1).is_none());
        thread.join().unwrap();
    }

    #[test]
    fn skips_incomplete_entries_and_clamps_future_cache_locks() {
        let partial = br#"{"properties":{"timeseries":[
          {"time":"2025-01-01T00:00:00Z","data":{"instant":{"details":{"air_temperature":2}}}},
          {"time":"2025-01-01T01:00:00Z","data":{"instant":{"details":{
            "air_temperature":3,"cloud_area_fraction":40,"wind_speed":5}},
            "next_1_hours":{"summary":{"symbol_code":"fair_day"}}}}
        ]}}"#;
        let hours = normalize(partial).unwrap();
        assert_eq!(hours.len(), 1);
        assert_eq!(hours[0].symbol, "fair_day");

        let now = 1_750_507_200;
        let mut cache = Cache {
            expires: now + 30 * 86400,
            retry_at: now + 30 * 86400,
            ..Cache::default()
        };
        cache.clamp_timestamps(now);
        assert_eq!(cache.expires, now);
        assert_eq!(cache.retry_at, now);

        // Unavailable snapshot without current hour must not return stray future lists.
        let far_future = Cache {
            expires: now + 3600,
            hours: vec![Hour {
                at: now + 12 * 3600,
                cloud: 50.0,
                wind: 4.0,
                wind_from_deg: None,
                temperature: 5.0,
                amount: 0.0,
                symbol: "cloudy".into(),
            }],
            ..Cache::default()
        };
        let snap = far_future.snapshot(now, true);
        assert!(snap.state == State::Unavailable);
        assert!(snap.current.is_none() && snap.hourly.is_empty() && snap.daily_samples.is_empty());
    }

    #[test]
    fn weather_sky_and_status_use_forecast_coordinates_not_scene_viewpoint() {
        use std::ffi::OsString;

        let options = Options::parse_with_env(
            ["--lat", "37.5665", "--lon", "126.9780", "--fixture"]
                .into_iter()
                .map(OsString::from),
            |_| Ok(None),
        )
        .unwrap();
        let registry = pixel_weather::registry();
        let selected = registry.select(options.scene_place()).unwrap();
        assert_eq!(selected.id, "tjern");
        let viewpoint = selected.location.unwrap();
        assert_ne!(Some(viewpoint), options.location);

        let mut weather = Weather::start(options).unwrap();
        let ts = weather.snapshot().hourly[0].observation.forecast_at_unix;
        let (sky, _, _, at) = weather.current(Some(ts));
        let sky = sky.expect("sky must be computed when location is set");
        assert_eq!(at, Some(ts));

        let expected = Sky::at(ts as f64, 37.5665, 126.978);
        let from_viewpoint = Sky::at(ts as f64, viewpoint.0, viewpoint.1);
        assert_eq!(sky.sun_elevation, expected.sun_elevation);
        assert_eq!(sky.sun_hour_angle, expected.sun_hour_angle);
        assert_eq!(sky.moon_elevation, expected.moon_elevation);
        assert!(
            (sky.sun_elevation - from_viewpoint.sun_elevation).abs() > 1.0
                || (sky.sun_hour_angle - from_viewpoint.sun_hour_angle).abs() > 1.0,
            "Seoul and Selbu must not share identical sky geometry"
        );

        let theme = (selected.create)().panel_theme();
        let json = serde_json::to_value(weather.status(selected.id, at, theme)).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["scene_id"], "tjern");
        assert_eq!(json["latitude"], 37.5665);
        assert_eq!(json["longitude"], 126.978);
        assert_eq!(json["source"], "fixture");
        assert_eq!(json["state"], "fixture");

        // Without coordinates, MET mode does not spawn a worker or invent a location.
        let no_loc = Options::parse_with_env(
            [
                "--met-user-agent",
                "PixelWeather/0.5.0 (https://github.com/ovestokke/pixel-weather)",
            ]
            .into_iter()
            .map(OsString::from),
            |_| Ok(None),
        )
        .unwrap();
        let mut weather_no_loc = Weather::start(no_loc).unwrap();
        let (sky_no_loc, _, _, _) = weather_no_loc.current(None);
        assert!(sky_no_loc.is_none());
        let json_no_loc =
            serde_json::to_value(weather_no_loc.status("tjern", None, theme)).unwrap();
        assert_eq!(json_no_loc["version"], 1);
        assert_eq!(json_no_loc["scene_id"], "tjern");
        assert_eq!(json_no_loc["source"], "met");
        assert_eq!(json_no_loc["state"], "unavailable");
        assert!(json_no_loc["latitude"].is_null());
        assert!(json_no_loc["longitude"].is_null());
        assert!(json_no_loc["weather"].is_null());
    }
}
