use std::env;
use std::ffi::OsString;
use std::io;

use pixel_weather::{HudLocale, TempUnit};

pub(crate) enum Mode {
    Offline,
    Fixture,
    Met(String),
}

pub(crate) struct Options {
    pub(crate) location: (f64, f64),
    pub(crate) mode: Mode,
    pub(crate) status: bool,
    pub(crate) place_label: Option<String>,
    pub(crate) hud_locale: HudLocale,
    pub(crate) temp_unit: TempUnit,
}

impl Options {
    pub(crate) fn parse(mut args: impl Iterator<Item = OsString>) -> io::Result<Self> {
        let mut coords = [None, None];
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
                Some("--status") => status = true,
                Some("--place-label") => {
                    let label = value(&mut args, &flag)?;
                    if place_label.is_some() || label.trim().is_empty() {
                        return Err(invalid("--place-label requires one non-empty label"));
                    }
                    place_label = Some(label);
                }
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
        let (lat, lon) = match (lat, lon) {
            (Some(lat), Some(lon)) => (
                coordinate(lat, "--lat", 90.0)?,
                coordinate(lon, "--lon", 180.0)?,
            ),
            (None, None) => {
                let env_lat = optional_env("PIXEL_WEATHER_LAT")?;
                let env_lon = optional_env("PIXEL_WEATHER_LON")?;
                if env_lat.is_some() != env_lon.is_some() {
                    return Err(invalid(
                        "set both PIXEL_WEATHER_LAT and PIXEL_WEATHER_LON together",
                    ));
                }
                match (env_lat, env_lon) {
                    (Some(lat), Some(lon)) => (
                        coordinate(lat, "PIXEL_WEATHER_LAT", 90.0)?,
                        coordinate(lon, "PIXEL_WEATHER_LON", 180.0)?,
                    ),
                    (None, None) => (63.4305, 10.3951),
                    _ => unreachable!(),
                }
            }
            _ => unreachable!(),
        };
        let mode = match mode {
            Some(mode) => mode, // In particular, --offline and --fixture ignore any inherited UA.
            None => match optional_env("PIXEL_WEATHER_MET_USER_AGENT")? {
                Some(ua) if !ua.trim().is_empty() => met_mode(ua)?,
                _ => Mode::Offline,
            },
        };
        Ok(Self {
            location: (lat, lon),
            mode,
            status,
            place_label,
            hud_locale: hud_locale.unwrap_or_default(),
            temp_unit: temp_unit.unwrap_or_default(),
        })
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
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
        let parse = |args: &[&str]| Options::parse(args.iter().map(OsString::from));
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
        assert_eq!(options.location, (63.4305, -10.3951));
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
}
