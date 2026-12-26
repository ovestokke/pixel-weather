use std::io::{self, Write};

use pixel_weather::weather::{Conditions, Precipitation, Sky};
use pixel_weather::{HEIGHT, Hud, HudLocale, MotifKind, Scene, Season, TempUnit, WIDTH};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let motif_name = args
        .next()
        .expect("motif name (fjord, bryggene, tjern, munkegata, new_york)");
    let place = if motif_name == "new_york" {
        "New York"
    } else {
        "Trondheim"
    };
    let mode = args.next().expect("weather demo name");
    let frames: usize = args.next().expect("frame count").parse().expect("integer");
    let mut scene = MotifKind::parse(&motif_name)
        .and_then(MotifKind::build)
        .unwrap_or_else(|| panic!("unknown or unimplemented motif: {motif_name}"));
    let mut sky = Sky {
        sun_elevation: 26.0,
        sun_hour_angle: 12.0,
        moon_elevation: -20.0,
        moon_hour_angle: 0.0,
        moon_phase: 0.0,
    };
    let mut c = Conditions::default();
    let mut use_reference = false;
    match mode.as_str() {
        "reference" => use_reference = true,
        "clear" => c.cloud = 0.13,
        "chilly" => {
            c.cloud = 0.25;
            c.chilly = true;
        }
        "kelvin" => {
            c.cloud = 0.18;
            c.chilly = true;
            scene.set_hud(Hud::with_options(
                place,
                Some((4.0, 3.2, Some(245.0))),
                HudLocale::Norwegian,
                TempUnit::Kelvin,
            ));
        }
        "sunrise" => {
            sky.sun_elevation = 3.0;
            sky.sun_hour_angle = -49.0;
        }
        "sunset" => {
            sky.sun_elevation = 2.0;
            sky.sun_hour_angle = 35.0;
        }
        "blue-hour" => sky.sun_elevation = -6.0,
        "night" | "dark" | "christmas" => {
            sky.sun_elevation = -21.0;
            sky.moon_elevation = 20.0;
            sky.moon_hour_angle = 17.0;
            sky.moon_phase = if mode == "dark" { 0.0 } else { 0.36 };
        }
        "cloudy" => c.cloud = 0.95,
        "fog" => {
            c.cloud = 0.74;
            c.fog = true;
        }
        "rain" | "rain-night" | "storm" | "sleet" | "snow" => {
            c.cloud = 0.87;
            c.wind = 6.0;
            c.intensity = 0.61;
            c.precipitation = match mode.as_str() {
                "snow" => Precipitation::Snow,
                "sleet" => Precipitation::Sleet,
                "rain-night" => {
                    sky.sun_elevation = -16.0;
                    Precipitation::Rain
                }
                "storm" => {
                    sky.sun_elevation = 12.0;
                    c.wind = 26.0;
                    c.intensity = 0.98;
                    c.thunder = true;
                    Precipitation::Rain
                }
                _ => Precipitation::Rain,
            };
        }
        "wind" => c.wind = 18.0,
        "frozen" => {
            c.cloud = 0.18;
            c.frozen = true;
        }
        "frozen-night" => {
            sky.sun_elevation = -21.0;
            sky.moon_elevation = 20.0;
            sky.moon_hour_angle = 17.0;
            sky.moon_phase = 0.42;
            c.cloud = 0.12;
            c.frozen = true;
        }
        "frozen-snow" => {
            c.cloud = 0.85;
            c.wind = 5.0;
            c.intensity = 0.58;
            c.precipitation = Precipitation::Snow;
            c.frozen = true;
        }
        "frozen-christmas" => {
            sky.sun_elevation = -19.0;
            sky.moon_elevation = 20.0;
            sky.moon_hour_angle = 17.0;
            sky.moon_phase = 0.42;
            c.cloud = 0.65;
            c.wind = 3.0;
            c.intensity = 0.35;
            c.precipitation = Precipitation::Snow;
            c.frozen = true;
        }
        _ => panic!("unknown scene mode {mode}"),
    }
    // Demo snapshots can specify an independent history, even under clear skies.
    let mut snow_mm = if c.precipitation == Precipitation::Snow {
        4.0
    } else {
        0.0
    };
    let mut hud = false;
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--hud" => hud = true,
            "--snow-mm" => {
                snow_mm = args
                    .next()
                    .expect("snow water equivalent")
                    .parse()
                    .expect("number")
            }
            _ => panic!("unknown option {flag}"),
        }
    }
    if hud && mode != "kelvin" {
        let temperature = if c.frozen {
            -6.0
        } else if c.precipitation == Precipitation::Snow {
            -1.0
        } else if c.chilly || c.precipitation == Precipitation::Sleet {
            2.0
        } else {
            12.0
        };
        scene.set_hud(Hud::new(place, Some((temperature, c.wind, Some(245.0)))));
    }
    if matches!(mode.as_str(), "christmas" | "frozen-christmas") {
        scene.set_season(Season::Christmas);
    }
    if !use_reference {
        scene.set_weather_with_ground(sky, c, pixel_weather::GroundState::new(0, snow_mm));
    }
    let mut out = vec![0; WIDTH * HEIGHT * 4];
    let mut stdout = io::stdout().lock();
    for i in 0..frames {
        let t = if frames == 1 && mode == "storm" {
            82.0 / 192.0
        } else {
            i as f64 / frames as f64
        };
        scene.draw(std::f64::consts::TAU * t);
        scene.write_rgba(&mut out);
        stdout.write_all(&out)?;
    }
    Ok(())
}
