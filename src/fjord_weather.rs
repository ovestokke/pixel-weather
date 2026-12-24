use crate::weather::{Conditions, Precipitation, Sky};
use crate::{HEIGHT, HORIZON, RGBA, WIDTH};

const CLEAR_SKYLINE: &[u8; WIDTH * HORIZON] = include_bytes!("../assets/fjord/skyline-no-sun.idx");
pub(crate) const CLOUD: u8 = 27;
pub(crate) const CLOUD_EDGE: u8 = 28;
pub(crate) const FALL: u8 = 29;
pub(crate) const HAZE: u8 = 30;
pub(crate) const LIGHT: u8 = 31;

// Indexed palette anchors in the same order as the reference artwork.
const DAWN: [u32; 27] = [
    0x667fa3, 0x8798b0, 0xb7abb7, 0xd5b3b0, 0xe9bfa8, 0xffdfac, 0xdfc9bb, 0xa2a8b5, 0x798ca6,
    0x637b98, 0x506785, 0x3e526e, 0x304159, 0x24354b, 0x1b2b3d, 0x5e7c7c, 0x7d9690, 0x9ca49a,
    0x6a8f9e, 0x809eaa, 0xa1aeb5, 0xd5b3aa, 0x517989, 0x426779, 0x355468, 0x2a4359, 0xbd805f,
];
const SUNSET: [u32; 27] = [
    0x675c87, 0x927491, 0xc28b98, 0xe0a1a0, 0xeeb494, 0xffdb9c, 0xf0c7ac, 0xab8b9b, 0x87768f,
    0x6d627e, 0x565573, 0x454764, 0x353b56, 0x283049, 0x20273d, 0x647075, 0x8c8580, 0xb09982,
    0x81738d, 0x9b7c8e, 0xbd8895, 0xe7a591, 0x635b77, 0x504e6c, 0x42435f, 0x34394f, 0xc97b56,
];
const BLUE: [u32; 27] = [
    0x242d54, 0x313964, 0x464670, 0x5d5579, 0x786783, 0xd8d7ba, 0xa8a7b3, 0x68728b, 0x505c78,
    0x414f6b, 0x38435e, 0x29354f, 0x212b43, 0x182338, 0x131b2f, 0x4a5967, 0x596875, 0x777e81,
    0x495b78, 0x566785, 0x68728e, 0x837a9b, 0x3d4c68, 0x32405c, 0x28364e, 0x202c42, 0x866268,
];
const NIGHT: [u32; 27] = [
    0x11182f, 0x17223c, 0x202c48, 0x273652, 0x374460, 0x9caec0, 0x687d96, 0x526581, 0x3a4b67,
    0x2e405b, 0x263953, 0x203048, 0x18273d, 0x121f32, 0x0d182a, 0x304c54, 0x456269, 0x608181,
    0x304761, 0x3a536e, 0x45617d, 0x65819a, 0x293e56, 0x23354c, 0x1d2c41, 0x162538, 0x6c4c47,
];

fn rgb(color: u32) -> [u8; 3] {
    [(color >> 16) as u8, (color >> 8) as u8, color as u8]
}

fn blend(a: [u8; 3], b: [u8; 3], amount: f64) -> [u8; 3] {
    std::array::from_fn(|i| {
        (f64::from(a[i]) + f64::from(i16::from(b[i]) - i16::from(a[i])) * amount).round() as u8
    })
}

pub(crate) struct Look {
    pub(crate) conditions: Conditions,
    pub(crate) glints: Option<(usize, bool)>, // centre x, moon instead of sun
}

impl Look {
    pub(crate) fn new(
        sky: Sky,
        mut c: Conditions,
        skyline: &mut [u8; WIDTH * HORIZON],
        palette: &mut [[u8; 8]; 32],
        sky_gap: Option<(i32, i32)>,
    ) -> Self {
        c.cloud = c.cloud.clamp(0.0, 1.0);
        c.wind = c.wind.clamp(0.0, 38.0);
        c.intensity = c.intensity.clamp(0.0, 1.0);
        let elev = sky.sun_elevation;
        let warm = if sky.sun_hour_angle < 0.0 {
            &DAWN
        } else {
            &SUNSET
        };
        let day = ((elev + 7.0) / 18.0).clamp(0.0, 1.0);
        let overcast = c
            .cloud
            .max(if c.precipitation != Precipitation::None {
                0.80
            } else {
                0.0
            })
            .max(if c.fog || c.thunder { 0.92 } else { 0.0 });
        let cloud_filter = (f64::from(overcast) * 1.25 - 0.25).clamp(0.0, 1.0);
        let storm = c.thunder || (c.wind >= 24.0 && c.precipitation != Precipitation::None);
        let mut colors: [[u8; 3]; 32] = [[0; 3]; 32];
        for (i, dst) in colors[..27].iter_mut().enumerate() {
            let [r, g, b, _] = RGBA[i];
            let clear = if elev < -6.0 {
                blend(
                    rgb(NIGHT[i]),
                    rgb(BLUE[i]),
                    ((elev + 14.0) / 8.0).clamp(0.0, 1.0),
                )
            } else if elev < 1.5 {
                blend(rgb(BLUE[i]), rgb(warm[i]), (elev + 6.0) / 7.5)
            } else {
                blend(
                    rgb(warm[i]),
                    [r, g, b],
                    ((elev - 1.5) / 11.0).clamp(0.0, 1.0),
                )
            };
            let luma = (u16::from(clear[0]) + 2 * u16::from(clear[1]) + u16::from(clear[2])) / 4;
            let gray = luma.saturating_sub(if storm { 48 } else { 12 });
            let mut color = blend(
                clear,
                [
                    gray.saturating_sub(9) as u8,
                    gray as u8,
                    gray.saturating_add(13).min(255) as u8,
                ],
                cloud_filter * 0.79,
            );
            if c.fog {
                color = blend(
                    color,
                    blend(rgb(0x515e72), rgb(0xb5c4c6), day),
                    if (7..=13).contains(&i) { 0.49 } else { 0.23 },
                );
            }
            // Frost on distant slopes and trees, not a white screen-wide tint.
            if c.precipitation == Precipitation::Snow && matches!(i, 6..=11 | 15..=17) {
                color = blend(color, blend(rgb(0x697f99), rgb(0xd0dce1), day), 0.26);
            }
            *dst = color;
        }
        colors[CLOUD as usize] = if storm {
            blend(rgb(0x151f33), rgb(0x37495c), day)
        } else {
            blend(colors[0], colors[7], 0.67)
        };
        colors[CLOUD_EDGE as usize] = blend(colors[3], colors[7], 0.51);
        colors[FALL as usize] = if c.precipitation == Precipitation::Snow {
            blend(rgb(0x819ab5), rgb(0xe4e9e9), day)
        } else {
            blend(rgb(0x485d76), rgb(0xa6c2c9), day)
        };
        colors[HAZE as usize] = blend(rgb(0x546781), rgb(0xb5c6c9), day);
        colors[LIGHT as usize] = blend(rgb(0xbecbd3), rgb(0xe0e8e1), day);

        skyline.copy_from_slice(CLEAR_SKYLINE);
        let clear_view = overcast < 0.75;
        let mut glints = None;
        if clear_view && elev < -7.0 && c.cloud < 0.44 {
            for i in 0..31 {
                let x = 5 + noise(i * 3) % 246;
                let y = 5 + noise(i * 3 + 1) % 49;
                if sky_pixel(skyline, x as i32, y as i32) {
                    skyline[y * WIDTH + x] = if i % 5 == 0 { LIGHT } else { HAZE };
                }
            }
        }
        if clear_view && elev > 0.0 {
            glints = disc(skyline, elev, sky.sun_hour_angle, None, sky_gap).map(|x| (x, false));
        } else if clear_view
            && elev < -4.0
            && sky.moon_elevation > 2.0
            && (0.09..=0.91).contains(&sky.moon_phase)
        {
            glints = disc(
                skyline,
                sky.moon_elevation,
                sky.moon_hour_angle,
                Some(sky.moon_phase),
                sky_gap,
            )
            .map(|x| (x, true));
            colors[LIGHT as usize] = rgb(0xe8e4c9);
        }
        clouds(skyline, overcast);
        for (dst, [r, g, b]) in palette.iter_mut().zip(colors) {
            *dst = [r, g, b, 255, r, g, b, 255];
        }
        Self {
            conditions: c,
            glints,
        }
    }

    pub(crate) fn water_effects(&self, phase: f64, pixels: &mut [u8]) {
        let c = self.conditions;
        let step = (phase / std::f64::consts::TAU * 192.0) as usize % 192;
        if matches!(c.precipitation, Precipitation::Rain | Precipitation::Sleet) {
            for i in 0..(8 + (c.intensity * 17.0) as usize) {
                let t = (step + noise(i + 303)) % 16;
                if t >= 9 {
                    continue;
                }
                let x = 7 + noise(i + 400) % 243;
                let y = HORIZON + 3 + noise(i + 503) % 66;
                for dx in [-1, 1] {
                    let at = x as i32 + dx * (t as i32 / 2 + 1);
                    dot(pixels, at, y as i32, if t < 3 { FALL } else { 20 });
                }
            }
        }
        if c.fog {
            for i in 0..18 {
                let drift = (phase.sin() * (3 + i % 4) as f64).round() as i32;
                let x = (noise(i + 23) % WIDTH) as i32 + drift;
                let y = (82 + noise(i + 51) % 68) as i32;
                let ink = if i % 4 == 0 {
                    HAZE
                } else if y < HORIZON as i32 {
                    CLOUD_EDGE
                } else {
                    20
                };
                run(pixels, x, y, (8 + noise(i + 73) % 53) as i32, ink);
            }
        }
        if c.wind >= 12.0 && !c.fog {
            let streaks = (c.wind - 6.0) as usize;
            for i in 0..streaks {
                let x = ((noise(i + 951) + (step / 2) * 8) % WIDTH) as i32;
                let y = (126 + noise(i + 811) % 59) as i32;
                run(pixels, x, y, (2 + noise(i + 329) % 11) as i32, 20);
            }
        }
    }

    pub(crate) fn air_effects(&self, phase: f64, pixels: &mut [u8]) {
        let c = self.conditions;
        let step = (phase / std::f64::consts::TAU * 192.0) as usize % 192;
        if c.thunder && (81..=83).contains(&step) {
            // A small distant flash. No full-frame brightness pulse.
            for (x, y, dx, dy) in [(183, 41, -1, 1), (174, 50, 1, 0), (179, 50, -1, 1)] {
                for k in 0..9 {
                    dot(pixels, x + k * dx, y + k * dy, LIGHT);
                }
            }
        }
        if c.precipitation == Precipitation::None {
            return;
        }
        let count = 54 + (c.intensity * 160.0) as usize;
        let wind = 1 + (c.wind / 9.0) as usize;
        for i in 0..count {
            let x0 = noise(i + 701) % WIDTH;
            let y0 = noise(i + 313) % 192;
            let snow = c.precipitation == Precipitation::Snow
                || (c.precipitation == Precipitation::Sleet && i % 3 == 0);
            if snow {
                let y = (y0 + step * (1 + i % 2)) % 192;
                let sway = ((step + i * 7) % 24).abs_diff(12) / 3;
                let x = (x0 + (step / 3) * wind * 4 + sway) % WIDTH;
                dot(pixels, x as i32, y as i32, FALL);
                if i % 11 == 0 {
                    dot(pixels, x as i32 + 1, y as i32, FALL);
                    dot(pixels, x as i32, y as i32 + 1, HAZE);
                }
            } else {
                let y = ((y0 + step * (5 + i % 3)) % 192) as i32;
                let slope = if wind >= 3 { 1 } else { 2 };
                let speed = if wind >= 3 { 8 } else { 4 };
                let x = (x0.wrapping_sub(step * speed) % WIDTH) as i32;
                let len = if c.intensity > 0.72 { 6 } else { 4 };
                for k in 0..len {
                    dot(
                        pixels,
                        x - (len - 1 - k) / slope,
                        y + k - 2,
                        if k == 0 || i % 4 == 0 { HAZE } else { FALL },
                    );
                }
            }
        }
    }
}

fn sky_pixel(pixels: &[u8], x: i32, y: i32) -> bool {
    (0..WIDTH as i32).contains(&x)
        && (0..HORIZON as i32).contains(&y)
        && pixels[y as usize * WIDTH + x as usize] < 5
}

fn disc(
    pixels: &mut [u8],
    elevation: f64,
    hour_angle: f64,
    phase: Option<f64>,
    sky_gap: Option<(i32, i32)>,
) -> Option<usize> {
    let mut x = (135.0 + hour_angle * 0.62).round().clamp(60.0, 195.0) as i32;
    let y = (57.0 - elevation * 0.76).round().clamp(15.0, 57.0) as i32;
    let r = if phase.is_some() { 8 } else { 10 };
    if let Some((left, right)) = sky_gap
        && y - r < crate::hud::HUD_ROWS as i32
    {
        let margin = r + 6;
        if left + margin <= right - margin {
            x = x.clamp(left + margin, right - margin);
        }
    }
    let mut visible = 0;
    let (terminator, waxing) = phase.map_or((-1.0, true), |p| {
        ((std::f64::consts::TAU * p).cos(), p < 0.5)
    });
    let ink = if phase.is_some() { LIGHT } else { 5 };
    for dy in -r..=r {
        let row = f64::from(r * r - dy * dy).sqrt();
        let limit = row as i32;
        for dx in -limit..=limit {
            let side = if waxing { dx } else { -dx };
            if f64::from(side) >= row * terminator && sky_pixel(pixels, x + dx, y + dy) {
                dot(pixels, x + dx, y + dy, ink);
                visible += 1;
            }
        }
    }
    (visible > 12).then_some(x as usize)
}

fn clouds(pixels: &mut [u8], cover: f32) {
    let clusters = [
        (1, 15, 74),
        (166, 20, 85),
        (52, 33, 75),
        (104, 22, 111),
        (-14, 41, 116),
        (157, 41, 105),
        (17, 8, 140),
        (60, 53, 147),
    ];
    for (x, y, w) in clusters.into_iter().take((cover * 9.0) as usize) {
        for (dx, dy, len, ink) in [
            (14, 0, w - 24, CLOUD_EDGE),
            (6, 2, w - 10, CLOUD),
            (0, 4, w, CLOUD),
            (5, 6, w - 6, CLOUD),
            (17, 7, w - 27, CLOUD_EDGE),
        ] {
            for px in x + dx..x + dx + len {
                if sky_pixel(pixels, px, y + dy) {
                    dot(pixels, px, y + dy, ink);
                }
            }
        }
    }
}

fn dot(pixels: &mut [u8], x: i32, y: i32, ink: u8) {
    if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
        pixels[y as usize * WIDTH + x as usize] = ink;
    }
}

fn run(pixels: &mut [u8], x: i32, y: i32, len: i32, ink: u8) {
    let row = y as usize * WIDTH;
    let a = x.clamp(0, WIDTH as i32) as usize;
    let b = (x + len).clamp(0, WIDTH as i32) as usize;
    pixels[row + a..row + b].fill(ink);
}

fn noise(i: usize) -> usize {
    let mut v = (i as u32).wrapping_add(0x9e3779b9);
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846ca68b);
    (v ^ (v >> 16)) as usize
}
