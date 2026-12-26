//! Shared indexed-palette animation, lighting, water, and weather building blocks.
//!
//! All helpers operate deterministically on the 256×190 indexed canvas with at most
//! 32 palette colors and zero per-frame heap allocation.

use crate::weather::{Conditions, Precipitation, Sky};
use crate::{DISPLAY_BYTES, DISPLAY_WIDTH, HEIGHT, WIDTH};

pub const CLOUD: u8 = 27;
pub const CLOUD_EDGE: u8 = 28;
pub const FALL: u8 = 29;
pub const HAZE: u8 = 30;
pub const LIGHT: u8 = 31;

/// Motif-specific 27-color palette anchors for astronomical lighting and weather.
pub struct PaletteAnchors {
    pub day_rgba: &'static [[u8; 4]; 27],
    pub dawn: &'static [u32; 27],
    pub sunset: &'static [u32; 27],
    pub blue: &'static [u32; 27],
    pub night: &'static [u32; 27],
    pub fog_strong: fn(usize) -> bool,
    pub frost: fn(usize) -> bool,
    pub sun_ink: u8,
    pub cloud_a: usize,
    pub cloud_b: usize,
    pub cloud_edge_a: usize,
}

/// Motif-specific water reflection and glint parameters.
pub struct WaterSpec {
    pub horizon: usize,
    pub band_for_depth: fn(usize) -> usize,
    pub reflections: &'static [[u8; 27]],
    pub glints: &'static [(usize, usize, isize)],
    pub sun_glint_pale: u8,
    pub sun_glint_bright: u8,
    pub moon_glint_pale: u8,
    pub moon_glint_bright: u8,
}

/// Reusable local animated foreground patch (e.g. bobbing boat, waterfall, chimney smoke).
#[allow(dead_code)]
pub struct SpritePatch<'a> {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub transparent: u8,
    pub pixels: &'a [u8],
}

pub struct WeatherLook {
    pub conditions: Conditions,
    pub glints: Option<(usize, bool)>,
}

pub fn rgb(color: u32) -> [u8; 3] {
    [(color >> 16) as u8, (color >> 8) as u8, color as u8]
}

pub fn blend(a: [u8; 3], b: [u8; 3], amount: f64) -> [u8; 3] {
    std::array::from_fn(|i| {
        (f64::from(a[i]) + f64::from(i16::from(b[i]) - i16::from(a[i])) * amount).round() as u8
    })
}

/// Compute palette colors, stars, celestial disc, and clouds for a scene's skyline.
#[allow(clippy::too_many_arguments)]
pub fn apply_sky_and_palette(
    anchors: &PaletteAnchors,
    clear_skyline: &[u8],
    horizon: usize,
    sky_inks: u8,
    sky: Sky,
    mut c: Conditions,
    skyline: &mut [u8],
    palette: &mut [[u8; 8]; 32],
    sky_gap: Option<(i32, i32)>,
) -> WeatherLook {
    debug_assert_eq!(clear_skyline.len(), WIDTH * horizon);
    debug_assert_eq!(skyline.len(), WIDTH * horizon);

    c.cloud = c.cloud.clamp(0.0, 1.0);
    c.wind = c.wind.clamp(0.0, 38.0);
    c.intensity = c.intensity.clamp(0.0, 1.0);

    let elev = sky.sun_elevation;
    let warm = if sky.sun_hour_angle < 0.0 {
        anchors.dawn
    } else {
        anchors.sunset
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
        let [r, g, b, _] = anchors.day_rgba[i];
        let clear = if elev < -6.0 {
            blend(
                rgb(anchors.night[i]),
                rgb(anchors.blue[i]),
                ((elev + 14.0) / 8.0).clamp(0.0, 1.0),
            )
        } else if elev < 1.5 {
            blend(rgb(anchors.blue[i]), rgb(warm[i]), (elev + 6.0) / 7.5)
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
                if (anchors.fog_strong)(i) { 0.49 } else { 0.23 },
            );
        }
        *dst = color;
    }

    colors[CLOUD as usize] = if storm {
        blend(rgb(0x151f33), rgb(0x37495c), day)
    } else {
        blend(colors[anchors.cloud_a], colors[anchors.cloud_b], 0.67)
    };
    colors[CLOUD_EDGE as usize] =
        blend(colors[anchors.cloud_edge_a], colors[anchors.cloud_b], 0.51);
    colors[FALL as usize] = if c.precipitation == Precipitation::Snow {
        blend(rgb(0x819ab5), rgb(0xe4e9e9), day)
    } else {
        blend(rgb(0x485d76), rgb(0xa6c2c9), day)
    };
    colors[HAZE as usize] = blend(rgb(0x546781), rgb(0xb5c6c9), day);
    colors[LIGHT as usize] = blend(rgb(0xbecbd3), rgb(0xe0e8e1), day);

    skyline.copy_from_slice(clear_skyline);
    let clear_view = overcast < 0.75;
    let mut glints = None;
    if clear_view && elev < -7.0 && c.cloud < 0.44 {
        for i in 0..31 {
            let x = 5 + noise(i * 3) % 246;
            let y = 5 + noise(i * 3 + 1) % 49;
            if sky_pixel(skyline, horizon, sky_inks, x as i32, y as i32) {
                skyline[y * WIDTH + x] = if i % 5 == 0 { LIGHT } else { HAZE };
            }
        }
    }
    if clear_view && elev > 0.0 {
        glints = draw_disc(
            skyline,
            horizon,
            sky_inks,
            anchors.sun_ink,
            elev,
            sky.sun_hour_angle,
            None,
            sky_gap,
        )
        .map(|x| (x, false));
    } else if clear_view
        && elev < -4.0
        && sky.moon_elevation > 2.0
        && (0.09..=0.91).contains(&sky.moon_phase)
    {
        glints = draw_disc(
            skyline,
            horizon,
            sky_inks,
            anchors.sun_ink,
            sky.moon_elevation,
            sky.moon_hour_angle,
            Some(sky.moon_phase),
            sky_gap,
        )
        .map(|x| (x, true));
        colors[LIGHT as usize] = rgb(0xe8e4c9);
    }
    draw_clouds(skyline, horizon, sky_inks, overcast);
    for (dst, [r, g, b]) in palette.iter_mut().zip(colors) {
        *dst = [r, g, b, 255, r, g, b, 255];
    }
    WeatherLook {
        conditions: c,
        glints,
    }
}

pub fn draw_water_reflection(
    water: &mut [u8],
    reflection_source: &[u8],
    spec: &WaterSpec,
    phase: f64,
) {
    let horizon = spec.horizon;
    for (z, row) in water.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
        let band = (spec.band_for_depth)(z);
        let depth = z as f64;
        let shift = ((0.6 + depth / 24.0)
            * ((depth * 1.35 + phase).sin() + 0.5 * (depth * 0.71 - 2.0 * phase).sin()))
        .round_ties_even() as isize;
        let sample = horizon
            - 1
            - (depth * 0.82 + (depth / 6.0).min(1.2) * (depth * 1.3 + phase).sin())
                .round_ties_even() as usize;
        let source = &reflection_source[sample * WIDTH..(sample + 1) * WIDTH];
        let table = &spec.reflections[band];
        let left = shift.max(0) as usize;
        let right = (-shift).max(0) as usize;
        row[..left].fill(table[source[0] as usize]);
        row[WIDTH - right..].fill(table[source[WIDTH - 1] as usize]);
        for (dst, &src) in row[left..WIDTH - right]
            .iter_mut()
            .zip(&source[right..WIDTH - left])
        {
            *dst = table[src as usize];
        }
    }
}

pub fn draw_glints(water: &mut [u8], spec: &WaterSpec, phase: f64, glints: Option<(usize, bool)>) {
    let Some((x, moon)) = glints else {
        return;
    };
    let pale = if moon {
        spec.moon_glint_pale
    } else {
        spec.sun_glint_pale
    };
    let bright = if moon {
        spec.moon_glint_bright
    } else {
        spec.sun_glint_bright
    };
    for &(z, width, offset) in spec.glints {
        if moon && z > 36 {
            break;
        }
        let wave = (phase + z as f64 * 1.53).sin();
        let motion = (2.0 * wave).round_ties_even() as isize;
        let mut width = (width as isize + motion) as usize;
        if moon {
            width = width.div_ceil(2);
        }
        let pos = (x as isize + offset + motion) as usize - width / 2;
        let start = z * WIDTH + pos;
        water[start - 2..start + width + 2].fill(pale);
        if z < 40 || wave > 0.0 {
            water[start..start + width].fill(bright);
        }
    }
}

pub fn draw_frozen_surface(
    water: &mut [u8],
    reflection_source: &[u8],
    spec: &WaterSpec,
    light_ice: u8,
    mid_ice: u8,
    dark_ice: u8,
) {
    let horizon = spec.horizon;
    let rows = water.len() / WIDTH;
    for (z, row) in water.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
        let band = (spec.band_for_depth)(z);
        let sample = horizon.saturating_sub(1 + (z * 3 / 4).min(horizon - 1));
        let source = &reflection_source[sample * WIDTH..(sample + 1) * WIDTH];
        let table = &spec.reflections[band];
        // Smooth, solid horizontal ice bands with crisp shore-edge shadows and no pixel noise.
        let band_ice = if z < rows / 3 {
            light_ice
        } else if z < (rows * 3) / 4 {
            mid_ice
        } else {
            dark_ice
        };
        for (x, (dst, &src)) in row.iter_mut().zip(source).enumerate() {
            // Keep clean horizontal shore reflection strips near the shoreline only.
            let near_shore = z < 5 || (z < 12 && !(62..=WIDTH - 62).contains(&x));
            *dst = if near_shore {
                table[src as usize]
            } else {
                band_ice
            };
        }
    }
    // Painterly solid ice-sheen shelves (horizontal clusters, matching the art contract).
    for &(x0, z0, len, ink) in &[
        (36i32, 8i32, 48i32, light_ice),
        (142, 11, 56, light_ice),
        (84, 18, 72, light_ice),
        (24, 24, 38, dark_ice),
        (178, 28, 44, light_ice),
        (64, 34, 60, light_ice),
        (132, 40, 52, dark_ice),
        (42, 47, 68, mid_ice),
        (154, 53, 46, light_ice),
        (92, 58, 54, dark_ice),
    ] {
        if (0..rows as i32).contains(&z0) {
            let row = z0 as usize * WIDTH;
            let a = x0.clamp(0, WIDTH as i32) as usize;
            let b = (x0 + len).clamp(0, WIDTH as i32) as usize;
            water[row + a..row + b].fill(ink);
        }
    }
    // Crisp, subtle hairline ice cracks.
    for &(x0, z0, len, dx) in &[
        (68i32, 16i32, 24i32, 1i32),
        (164, 24, 26, -1),
        (96, 42, 20, 1),
        (142, 50, 22, -1),
    ] {
        for k in 0..len {
            let x = x0 + k * dx;
            let z = z0 + k / 4;
            if (0..WIDTH as i32).contains(&x) && (0..rows as i32).contains(&z) {
                water[z as usize * WIDTH + x as usize] = dark_ice;
            }
        }
    }
}

pub fn draw_water_weather(
    pixels: &mut [u8],
    horizon: usize,
    ripple_ink: u8,
    c: Conditions,
    phase: f64,
) {
    let step = (phase / std::f64::consts::TAU * 192.0) as usize % 192;
    let water_rows = HEIGHT.saturating_sub(horizon + 6).max(1);
    if !c.frozen && matches!(c.precipitation, Precipitation::Rain | Precipitation::Sleet) {
        for i in 0..(8 + (c.intensity * 17.0) as usize) {
            let t = (step + noise(i + 303)) % 16;
            if t >= 9 {
                continue;
            }
            let x = 7 + noise(i + 400) % 243;
            let y = horizon + 3 + noise(i + 503) % water_rows;
            for dx in [-1, 1] {
                let at = x as i32 + dx * (t as i32 / 2 + 1);
                dot(pixels, at, y as i32, if t < 3 { FALL } else { ripple_ink });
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
            } else if y < horizon as i32 {
                CLOUD_EDGE
            } else {
                ripple_ink
            };
            run(pixels, x, y, (8 + noise(i + 73) % 53) as i32, ink);
        }
    }
    if !c.frozen && c.wind >= 12.0 && !c.fog {
        let streaks = (c.wind - 6.0) as usize;
        let wind_base = horizon + 8;
        let wind_rows = HEIGHT.saturating_sub(wind_base + 5).max(1);
        for i in 0..streaks {
            let x = ((noise(i + 951) + (step / 2) * 8) % WIDTH) as i32;
            let y = (wind_base + noise(i + 811) % wind_rows) as i32;
            run(pixels, x, y, (2 + noise(i + 329) % 11) as i32, ripple_ink);
        }
    }
}

pub fn draw_air_weather(pixels: &mut [u8], c: Conditions, phase: f64) {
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

#[allow(dead_code)]
pub fn blit_patch(dst: &mut [u8], patch: &SpritePatch<'_>) {
    debug_assert_eq!(patch.pixels.len(), patch.width * patch.height);
    for row in 0..patch.height {
        let py = patch.y + row as i32;
        if !(0..HEIGHT as i32).contains(&py) {
            continue;
        }
        let dst_row = py as usize * WIDTH;
        let src_row = row * patch.width;
        for col in 0..patch.width {
            let px = patch.x + col as i32;
            if !(0..WIDTH as i32).contains(&px) {
                continue;
            }
            let ink = patch.pixels[src_row + col];
            if ink != patch.transparent {
                dst[dst_row + px as usize] = ink;
            }
        }
    }
}

pub fn write_rgba(pixels: &[u8; WIDTH * HEIGHT], palette: &[[u8; 8]; 32], out: &mut [u8]) {
    assert_eq!(out.len(), WIDTH * HEIGHT * 4);
    for (dst, &ink) in out.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
        let [r, g, b, a, ..] = palette[ink as usize];
        *dst = [r, g, b, a];
    }
}

pub fn write_rgba_2x(pixels: &[u8; WIDTH * HEIGHT], palette: &[[u8; 8]; 32], out: &mut [u8]) {
    assert_eq!(out.len(), DISPLAY_BYTES);
    let source = pixels.as_chunks::<WIDTH>().0;
    for (rows, src) in out
        .as_chunks_mut::<{ DISPLAY_WIDTH * 8 }>()
        .0
        .iter_mut()
        .zip(source)
    {
        let (top, bottom) = rows.split_at_mut(DISPLAY_WIDTH * 4);
        for (dst, &ink) in top.as_chunks_mut::<8>().0.iter_mut().zip(src) {
            *dst = palette[ink as usize];
        }
        bottom.copy_from_slice(top);
    }
}

fn sky_pixel(pixels: &[u8], horizon: usize, sky_inks: u8, x: i32, y: i32) -> bool {
    (0..WIDTH as i32).contains(&x)
        && (0..horizon as i32).contains(&y)
        && pixels[y as usize * WIDTH + x as usize] < sky_inks
}

#[allow(clippy::too_many_arguments)]
fn draw_disc(
    pixels: &mut [u8],
    horizon: usize,
    sky_inks: u8,
    sun_ink: u8,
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
    let ink = if phase.is_some() { LIGHT } else { sun_ink };
    for dy in -r..=r {
        let row = f64::from(r * r - dy * dy).sqrt();
        let limit = row as i32;
        for dx in -limit..=limit {
            let side = if waxing { dx } else { -dx };
            if f64::from(side) >= row * terminator
                && sky_pixel(pixels, horizon, sky_inks, x + dx, y + dy)
            {
                dot(pixels, x + dx, y + dy, ink);
                visible += 1;
            }
        }
    }
    (visible > 12).then_some(x as usize)
}

fn draw_clouds(pixels: &mut [u8], horizon: usize, sky_inks: u8, cover: f32) {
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
                if sky_pixel(pixels, horizon, sky_inks, px, y + dy) {
                    dot(pixels, px, y + dy, ink);
                }
            }
        }
    }
}

pub fn dot(pixels: &mut [u8], x: i32, y: i32, ink: u8) {
    if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
        pixels[y as usize * WIDTH + x as usize] = ink;
    }
}

pub fn run(pixels: &mut [u8], x: i32, y: i32, len: i32, ink: u8) {
    if !(0..HEIGHT as i32).contains(&y) || len <= 0 {
        return;
    }
    let row = y as usize * WIDTH;
    let a = x.clamp(0, WIDTH as i32) as usize;
    let b = (x + len).clamp(0, WIDTH as i32) as usize;
    pixels[row + a..row + b].fill(ink);
}

/// Tint only the motif's snow-receiving terrain inks, once per fresh palette.
pub fn tint_snow(anchors: &PaletteAnchors, palette: &mut [[u8; 8]; 32], sky: Sky, cover: u8) {
    if cover == 0 {
        return;
    }
    let day = ((sky.sun_elevation + 7.) / 18.).clamp(0., 1.);
    let snow = blend(rgb(0x697f99), rgb(0xd0dce1), day);
    for (i, ink) in palette[..27].iter_mut().enumerate() {
        if (anchors.frost)(i) {
            let [r, g, b] = blend(
                [ink[0], ink[1], ink[2]],
                snow,
                0.40 * f64::from(cover) / 255.,
            );
            *ink = [r, g, b, 255, r, g, b, 255];
        }
    }
}

pub fn noise(i: usize) -> usize {
    let mut v = (i as u32).wrapping_add(0x9e3779b9);
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846ca68b);
    (v ^ (v >> 16)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_patch_clips_at_edges_and_respects_transparency() {
        let mut canvas = [0u8; WIDTH * HEIGHT];
        let sprite = [255, 7, 8, 9, 255, 10];
        blit_patch(
            &mut canvas,
            &SpritePatch {
                x: -1,
                y: HEIGHT as i32 - 1,
                width: 3,
                height: 2,
                transparent: 255,
                pixels: &sprite,
            },
        );
        let row = (HEIGHT - 1) * WIDTH;
        assert_eq!(canvas[row], 7);
        assert_eq!(canvas[row + 1], 8);
        assert_eq!(canvas[row + 2], 0);
    }
}
