use std::env;
use std::ffi::OsString;
use std::io;

use pixel_weather::{HudLocale, ScenePlace, TempUnit};

pub(crate) enum Mode {
    Offline,
    Fixture,
    Met(String),
}

pub(crate) struct Options {
    pub(crate) location: Option<(f64, f64)>,
    pub(crate) country: Option<String>,
    pub(crate) region: Option<String>,
    pub(crate) city: Option<String>,
    pub(crate) mode: Mode,
    pub(crate) status: bool,
    pub(crate) place_label: Option<String>,
    pub(crate) hud_locale: HudLocale,
    pub(crate) temp_unit: TempUnit,
}

impl Options {
    pub(crate) fn parse(args: impl Iterator<Item = OsString>) -> io::Result<Self> {
        Self::parse_with_env(args, optional_env)
    }

    pub(crate) fn parse_with_env(
        mut args: impl Iterator<Item = OsString>,
        mut get_env: impl FnMut(&str) -> io::Result<Option<String>>,
    ) -> io::Result<Self> {
        let mut coords = [None, None];
        let mut country = None;
        let mut region = None;
        let mut city = None;
        let mut mode = None;
        let mut status = false;
        let mut place_label = None;
        let mut hud_locale = None;
        let mut temp_unit = None;
        while let Some(flag) = args.next() {
            match flag.to_str() {
                Some("--lat" | "--lon") => {
                    let i = usize::from(flag == "--lon");
                    if coords[i].is_some() {
                        return Err(invalid("duplicate coordinate"));
                    }
                    coords[i] = Some(value(&mut args, &flag)?);
                }
                Some("--country") => set_text(&mut country, &mut args, &flag)?,
                Some("--region") => set_text(&mut region, &mut args, &flag)?,
                Some("--city") => set_text(&mut city, &mut args, &flag)?,
                Some("--status") => status = true,
                Some("--place-label") => set_text(&mut place_label, &mut args, &flag)?,
                Some("--hud-locale") => {
                    let locale = match value(&mut args, &flag)?.as_str() {
                        "nb" => HudLocale::Norwegian,
                        "en" => HudLocale::English,
                        _ => return Err(invalid("--hud-locale must be en or nb")),
                    };
                    if hud_locale.replace(locale).is_some() {
                        return Err(invalid("duplicate --hud-locale"));
                    }
                }
                Some("--temp-unit") => {
                    let raw = value(&mut args, &flag)?;
                    let unit = match raw.to_ascii_lowercase().as_str() {
                        "c" | "celsius" => TempUnit::Celsius,
                        "k" | "kelvin" => TempUnit::Kelvin,
                        "f" | "fahrenheit" => {
                            return Err(invalid(
                                "Fahrenheit is forbidden; use c (Celsius) or k (Kelvin)",
                            ));
                        }
                        _ => return Err(invalid("--temp-unit must be c (Celsius) or k (Kelvin)")),
                    };
                    if temp_unit.replace(unit).is_some() {
                        return Err(invalid("duplicate --temp-unit"));
                    }
                }
                Some("--offline" | "--fixture" | "--met-user-agent") => {
                    if mode.is_some() {
                        return Err(invalid("select only one forecast mode"));
                    }
                    mode = Some(if flag == "--offline" {
                        Mode::Offline
                    } else if flag == "--fixture" {
                        Mode::Fixture
                    } else {
                        met_mode(value(&mut args, &flag)?)?
                    });
                }
                _ => {
                    return Err(invalid(format!(
                        "unknown option: {}",
                        flag.to_string_lossy()
                    )));
                }
            }
        }
        let [lat, lon] = coords;
        if lat.is_some() != lon.is_some() {
            return Err(invalid("specify both --lat and --lon together"));
        }
        let location = match (lat, lon) {
            (Some(lat), Some(lon)) => Some((
                coordinate(lat, "--lat", 90.0)?,
                coordinate(lon, "--lon", 180.0)?,
            )),
            (None, None) => {
                let env_lat = get_env("PIXEL_WEATHER_LAT")?;
                let env_lon = get_env("PIXEL_WEATHER_LON")?;
                if env_lat.is_some() != env_lon.is_some() {
                    return Err(invalid(
                        "set both PIXEL_WEATHER_LAT and PIXEL_WEATHER_LON together",
                    ));
                }
                match (env_lat, env_lon) {
                    (Some(lat), Some(lon)) => Some((
                        coordinate(lat, "PIXEL_WEATHER_LAT", 90.0)?,
                        coordinate(lon, "PIXEL_WEATHER_LON", 180.0)?,
                    )),
                    (None, None) => None,
                    _ => unreachable!(),
                }
            }
            _ => unreachable!(),
        };
        let mode = match mode {
            Some(mode) => mode, // In particular, --offline and --fixture ignore any inherited UA.
            None => match get_env("PIXEL_WEATHER_MET_USER_AGENT")? {
                Some(ua) if !ua.trim().is_empty() => met_mode(ua)?,
                _ => Mode::Offline,
            },
        };
        Ok(Self {
            location,
            country,
            region,
            city,
            mode,
            status,
            place_label,
            hud_locale: hud_locale.unwrap_or_default(),
            temp_unit: temp_unit.unwrap_or_default(),
        })
    }

    /// Place metadata for automatic scene selection. Never reads `--place-label`
    /// and never invents a default location when none was supplied.
    pub(crate) fn scene_place(&self) -> ScenePlace<'_> {
        ScenePlace {
            country: self.country.as_deref(),
            region: self.region.as_deref(),
            city: self.city.as_deref(),
            location: self.location,
        }
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn set_text(
    slot: &mut Option<String>,
    args: &mut impl Iterator<Item = OsString>,
    flag: &OsString,
) -> io::Result<()> {
    let text = value(args, flag)?;
    if slot.is_some() || text.trim().is_empty() {
        return Err(invalid(format!(
            "{} requires one non-empty value",
            flag.to_string_lossy()
        )));
    }
    *slot = Some(text);
    Ok(())
}

fn value(args: &mut impl Iterator<Item = OsString>, key: &OsString) -> io::Result<String> {
    args.next()
        .and_then(|v| v.into_string().ok())
        .filter(|v| !v.starts_with("--"))
        .ok_or_else(|| invalid(format!("{} requires a value", key.to_string_lossy())))
}

fn optional_env(key: &str) -> io::Result<Option<String>> {
    match env::var(key) {
        Ok(s) => Ok(Some(s)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(invalid(format!("{key} must be UTF-8"))),
    }
}

fn coordinate(input: String, label: &str, bound: f64) -> io::Result<f64> {
    let v = input
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() <= bound)
        .ok_or_else(|| invalid(format!("{label} must be between -{bound} and {bound}")))?;
    // Truncate at four decimals. Snap binary round-off at exact decimal boundaries.
    let scaled = v * 10_000.0;
    let integral = scaled.round();
    let n = if (scaled - integral).abs() <= scaled.abs() * f64::EPSILON {
        integral
    } else {
        scaled.trunc()
    } as i32;
    Ok(f64::from(n) / 10_000.0)
}

fn is_contact_token(part: &str) -> bool {
    let token = part
        .trim_matches(|c| matches!(c, '(' | ')' | '<' | '>' | ',' | ';'))
        .trim_start_matches('+');
    if let Some(rest) = token.strip_prefix("https://") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        return !host.is_empty()
            && host.contains('.')
            && !host.starts_with('.')
            && !host.ends_with('.')
            && host.chars().all(|c| !c.is_whitespace());
    }
    let email = token.strip_prefix("mailto:").unwrap_or(token);
    if let Some((local, domain)) = email.split_once('@') {
        return !local.is_empty()
            && !domain.is_empty()
            && !domain.contains('@')
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.');
    }
    false
}

fn met_mode(ua: String) -> io::Result<Mode> {
    let ua = ua.trim();
    // Require identification plus a contact URL or email, accepting standard RFC/MET forms
    // such as "App/1.0 (https://example.org/app)" or "App/1.0 (+https://example.org/app)".
    let mut parts = ua.split_whitespace();
    let has_app = parts
        .next()
        .is_some_and(|first| first.chars().any(|c| c.is_ascii_alphanumeric()));
    let has_contact = has_app && parts.any(is_contact_token);
    if !has_contact || ureq::http::HeaderValue::from_str(ua).is_err() {
        return Err(invalid(
            "MET User-Agent must include an application name and contact URL or email",
        ));
    }
    Ok(Mode::Met(ua.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_truncation_and_mode_are_checked_before_bind() {
        let parse =
            |args: &[&str]| Options::parse_with_env(args.iter().map(OsString::from), |_| Ok(None));
        let options = parse(&[
            "--lat",
            "63.430599",
            "--lon",
            "-10.39519",
            "--fixture",
            "--status",
            "--hud-locale",
            "en",
        ])
        .unwrap();
        assert_eq!(options.location, Some((63.4305, -10.3951)));
        assert!(options.status && matches!(options.mode, Mode::Fixture));
        assert_eq!(options.hud_locale, HudLocale::English);
        assert!(parse(&["--lat", "90.01", "--lon", "10.0"]).is_err());
        assert!(parse(&["--lat", "63.43", "--lon", "NaN"]).is_err());
        assert!(parse(&["--lat", "63.43"]).is_err());
        assert!(parse(&["--lon", "10.39"]).is_err());
        assert!(parse(&["--offline", "--fixture"]).is_err());
        assert!(parse(&["--met-user-agent", "curl"]).is_err());
        assert!(parse(&["--met-user-agent", "PixelWeather @"]).is_err());
        assert!(parse(&["--met-user-agent", "PixelWeather https://"]).is_err());
        assert!(
            parse(&[
                "--met-user-agent",
                "PixelWeather/0.1.0 (https://github.com/ovestokke/pixel-weather)"
            ])
            .is_ok()
        );
        assert!(
            parse(&[
                "--met-user-agent",
                "PixelWeather/0.1.0 (+https://github.com/ovestokke/pixel-weather)"
            ])
            .is_ok()
        );
        assert!(
            parse(&[
                "--met-user-agent",
                "PixelWeather/0.1.0 (mailto:weather@example.com)"
            ])
            .is_ok()
        );
        assert!(parse(&["--hud-locale", "fr"]).is_err());
        assert!(parse(&["--hud-locale", "en", "--hud-locale", "nb"]).is_err());
        assert_eq!(
            parse(&["--temp-unit", "k"]).unwrap().temp_unit,
            TempUnit::Kelvin
        );
        assert_eq!(
            parse(&["--temp-unit", "C"]).unwrap().temp_unit,
            TempUnit::Celsius
        );
        let err = parse(&["--temp-unit", "f"]).err().unwrap().to_string();
        assert!(err.contains("Fahrenheit is forbidden"));
        assert!(parse(&["--temp-unit", "fahrenheit"]).is_err());
        assert!(parse(&["--temp-unit", "c", "--temp-unit", "k"]).is_err());
    }

    #[test]
    fn place_options_and_optional_location_have_no_hardcoded_city() {
        let parse =
            |args: &[&str]| Options::parse_with_env(args.iter().map(OsString::from), |_| Ok(None));

        assert_eq!(parse(&[]).unwrap().location, None);
        let from_env = Options::parse_with_env(std::iter::empty(), |key| match key {
            "PIXEL_WEATHER_LAT" => Ok(Some("37.5665".into())),
            "PIXEL_WEATHER_LON" => Ok(Some("126.9780".into())),
            _ => Ok(None),
        })
        .unwrap();
        assert_eq!(from_env.scene_place().location, Some((37.5665, 126.978)));

        let explicit = parse(&[
            "--lat", "59.9139", "--lon", "10.7522", "--country", "NO", "--region", "NO-03",
            "--city", "Oslo", "--place-label", "Trondheim",
        ])
        .unwrap();
        let place = explicit.scene_place();
        assert_eq!(
            (place.location, place.country, place.region, place.city),
            (Some((59.9139, 10.7522)), Some("NO"), Some("NO-03"), Some("Oslo"))
        );

        let hud_only = parse(&[
            "--lat", "37.5665", "--lon", "126.9780", "--place-label", "Oslo, Norway",
        ])
        .unwrap();
        let place = hud_only.scene_place();
        assert_eq!(
            (place.location, place.country, place.region, place.city),
            (Some((37.5665, 126.978)), None, None, None)
        );

        for bad in [
            &["--country", "   "][..],
            &["--country", "NO", "--country", "SE"],
            &["--region", ""],
            &["--region", "NO-50", "--region", "NO-03"],
            &["--city", " "],
            &["--city", "Oslo", "--city", "Selbu"],
        ] {
            assert!(parse(bad).is_err());
        }
    }
}
