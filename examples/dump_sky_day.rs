use std::io::{self, Write};

use pixel_weather::weather::{Conditions, Sky};
use pixel_weather::{Fjord, HEIGHT, LOOP_SECONDS, WIDTH};

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let latitude: f64 = args.next().expect("latitude").parse().expect("number");
    let longitude: f64 = args.next().expect("longitude").parse().expect("number");
    let times: Vec<f64> = args.map(|s| s.parse().expect("UTC Unix seconds")).collect();
    let mut frame = Fjord::default();
    let mut rgba = vec![0; WIDTH * HEIGHT * 4];
    let mut out = io::stdout().lock();
    for (i, unix) in times.into_iter().enumerate() {
        let sky = Sky::at(unix, latitude, longitude);
        eprintln!(
            "{unix},{:.5},{:.5},{:.5},{:.5}",
            sky.sun_elevation, sky.moon_elevation, sky.sun_hour_angle, sky.moon_hour_angle
        );
        frame.set_weather(sky, Conditions::default());
        frame.draw(std::f64::consts::TAU * (i as f64 / 12.0 % LOOP_SECONDS) / LOOP_SECONDS);
        frame.write_rgba(&mut rgba);
        out.write_all(&rgba)?;
    }
    Ok(())
}
