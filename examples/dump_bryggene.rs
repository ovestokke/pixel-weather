use std::io::{self, Write};

use pixel_weather::{Bryggene, HEIGHT, WIDTH};

fn main() -> io::Result<()> {
    let frames: usize = std::env::args()
        .nth(1)
        .expect("frame count")
        .parse()
        .expect("integer");
    let mut bryggene = Bryggene::default();
    let mut out = vec![0; WIDTH * HEIGHT * 4];
    let mut stdout = io::stdout().lock();
    for i in 0..frames {
        bryggene.draw(std::f64::consts::TAU * i as f64 / frames as f64);
        bryggene.write_rgba(&mut out);
        stdout.write_all(&out)?;
    }
    Ok(())
}
