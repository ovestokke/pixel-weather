use std::io::{self, Write};

use pixel_weather::weather::{Conditions, Precipitation, Sky};
use pixel_weather::{Fjord, HEIGHT, Season, WIDTH};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("weather demo name");
    let frames: usize = args.next().expect("frame count").parse().expect("integer");
    let mut sky = Sky {
        sun_elevation: 26.0,
        sun_hour_angle: 12.0,
        moon_elevation: -20.0,
        moon_hour_angle: 0.0,
        moon_phase: 0.0,
    };
    let mut c = Conditions::default();
    match mode.as_str() {
        "clear" => c.cloud = 0.13,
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
        _ => panic!("unknown scene {mode}"),
    }
    let mut fjord = Fjord::default();
    if mode == "christmas" {
        fjord.set_season(Season::Christmas);
    }
    fjord.set_weather(sky, c);
    let mut out = vec![0; WIDTH * HEIGHT * 4];
    let mut stdout = io::stdout().lock();
    for i in 0..frames {
        let t = if frames == 1 && mode == "storm" {
            82.0 / 192.0
        } else {
            i as f64 / frames as f64
        };
        fjord.draw(std::f64::consts::TAU * t);
        fjord.write_rgba(&mut out);
        stdout.write_all(&out)?;
    }
    Ok(())
}
