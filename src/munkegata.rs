//! Torvet looking down Munkegata. The square is dry stone, not a water plane.

use std::f64::consts::TAU;

use crate::effects::{
    FALL, HAZE, LIGHT, PaletteAnchors, apply_sky_and_palette, blend, dot, draw_air_weather, noise,
    rgb, run, write_rgba, write_rgba_2x,
};
use crate::weather::{Conditions, Precipitation, Sky};
use crate::{HEIGHT, Hud, PanelTheme, Scene, Season, WIDTH};

type Canvas = [u8; WIDTH * HEIGHT];
const SKYLINE: &[u8; WIDTH * 127] = include_bytes!("../assets/munkegata/skyline.idx");
const CLOUDS: &[u8; WIDTH * 27] = include_bytes!("../assets/munkegata/clouds.idx");
const SQUARE: &[u8; WIDTH * (HEIGHT - 66)] = include_bytes!("../assets/munkegata/square.idx");
const MONUMENT: &[u8; 61 * 112] = include_bytes!("../assets/munkegata/monument.idx");
const POOLS: &[u8; WIDTH * (HEIGHT - 140)] = include_bytes!("../assets/munkegata/pools.idx");
const PALETTE: &[u8; 32 * 3] = include_bytes!("../assets/munkegata/palette.rgb");

// The approved still uses all 32 inks. In live weather, share greens with
// copper, reserve 14 for HUD shadows and free the top five weather slots.
const WEATHER_INK: [u8; 32] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 14, 13, 12, 15, 14, 13, 18, 18, 20, 21, 22, 23, 24, 25,
    26, 23, 16, 17, 19, 11,
];
const DAY: [[u8; 4]; 27] = {
    let mut colors = [[255; 4]; 27];
    let mut i = 0;
    while i < 32 {
        let j = WEATHER_INK[i] as usize;
        // In shared slots prefer the original copper, leaf and wood inks.
        if !matches!(i, 16 | 17 | 19 | 27) {
            colors[j] = [PALETTE[i * 3], PALETTE[i * 3 + 1], PALETTE[i * 3 + 2], 255];
        }
        i += 1;
    }
    colors
};
const ANCHORS: PaletteAnchors = PaletteAnchors {
    day_rgba: &DAY,
    dawn: &[
        0x637ca9, 0x8d9dbb, 0xbeb5bf, 0xeec5bb, 0xffdcba, 0xffefcc, 0x262942, 0x40425d, 0x5a607c,
        0x7b7d98, 0xa59fb0, 0xd9bdb7, 0x497572, 0x304f56, 0x203444, 0x83aaa0, 0x70647c, 0x978092,
        0x748953, 0xb69ca0, 0x703e4a, 0xb65549, 0xe37d57, 0x99624a, 0xe8985c, 0xffd08a, 0xe5b69b,
    ],
    sunset: &[
        0x584f83, 0x92688f, 0xca818c, 0xf3a57e, 0xffcc8d, 0xffe6b5, 0x211d36, 0x36314b, 0x544961,
        0x755e79, 0xad8190, 0xe1ae9a, 0x466863, 0x324553, 0x202337, 0x96a382, 0x60475e, 0x886076,
        0x7d794c, 0xb78283, 0x773541, 0xb44e41, 0xe97445, 0xa95d3d, 0xe9944d, 0xffdb85, 0xf0ac77,
    ],
    blue: &[
        0x222854, 0x354171, 0x52628e, 0x8d85a4, 0xdd9f98, 0xffdeae, 0x10142c, 0x202441, 0x343756,
        0x505070, 0x726b8a, 0x9a879d, 0x306075, 0x203e54, 0x132039, 0x598696, 0x35334f, 0x4c4564,
        0x41605b, 0x685c79, 0x4a283e, 0x743448, 0xa85450, 0x825050, 0xe88d52, 0xffcd78, 0xb97e71,
    ],
    night: &[
        0x0e1532, 0x162449, 0x223960, 0x36557e, 0x547297, 0xffe0a5, 0x090e23, 0x131b35, 0x212e4b,
        0x324567, 0x486186, 0x62769a, 0x245168, 0x153348, 0x0a192b, 0x42788b, 0x19223e, 0x263453,
        0x275254, 0x35486c, 0x321d35, 0x56283c, 0x833d46, 0x694150, 0xe88845, 0xffc86a, 0x875961,
    ],
    fog_strong: |i| matches!(i, 0..=4 | 10..=11),
    frost: |i| matches!(i, 12 | 13 | 18 | 19),
    sun_ink: 5,
    cloud_a: 0,
    cloud_b: 2,
    cloud_edge_a: 3,
};

fn doubled([r, g, b]: [u8; 3]) -> [u8; 8] {
    [r, g, b, 255, r, g, b, 255]
}

pub struct Munkegata {
    backdrop: Canvas,
    pixels: Canvas,
    palette: [[u8; 8]; 32],
    conditions: Option<Conditions>,
    lit: bool,
    hud: Option<Hud>,
    season: Season,
}

impl Default for Munkegata {
    fn default() -> Self {
        let mut scene = Self {
            backdrop: [0; WIDTH * HEIGHT],
            pixels: [0; WIDTH * HEIGHT],
            palette: std::array::from_fn(|i| {
                doubled([PALETTE[3 * i], PALETTE[3 * i + 1], PALETTE[3 * i + 2]])
            }),
            conditions: None,
            lit: false,
            hud: None,
            season: Season::Plain,
        };
        scene.backdrop[..SKYLINE.len()].copy_from_slice(SKYLINE);
        scene.compose(true);
        scene.draw(0.0);
        scene
    }
}

impl Munkegata {
    pub fn set_season(&mut self, season: Season) {
        self.season = season;
    }

    pub fn set_hud(&mut self, hud: Hud) {
        self.hud = Some(hud);
    }

    pub fn panel_theme(&self) -> PanelTheme {
        PanelTheme::from_palette_indices(&self.palette, 0, 4, 19)
    }

    pub fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        let skyline = &mut self.backdrop[..SKYLINE.len()];
        let look = apply_sky_and_palette(
            &ANCHORS,
            SKYLINE,
            127,
            5,
            sky,
            conditions,
            skyline,
            &mut self.palette,
            self.hud.as_ref().map(|h| h.sky_gap),
        );
        let c = look.conditions;
        self.conditions = Some(c);
        self.lit = sky.sun_elevation < 3.0 || c.fog || wet(c);
        for (i, ink) in skyline.iter_mut().enumerate() {
            // Only the cathedral and ridge recede fully into fog. Leave the
            // foreground statue dark even though it shares their stone inks.
            if SKYLINE[i] >= 6 {
                *ink = if c.fog {
                    match *ink {
                        7 | 8 | 13 => 10,
                        _ => HAZE,
                    }
                } else {
                    WEATHER_INK[*ink as usize]
                };
            }
        }
        // Rain cools and darkens the porous stone, not the electric lights.
        if wet(c) {
            let daylight = ((sky.sun_elevation + 8.0) / 18.0).clamp(0., 1.);
            self.palette[10] = doubled(blend(rgb(0x446795), rgb(0x819eb9), daylight));
            self.palette[11] = doubled(blend(rgb(0x628ab0), rgb(0xabc4d5), daylight));
            for (i, shade) in [(16, 7), (17, 8), (19, 9)] {
                let [r, g, b, ..] = self.palette[i];
                let [x, y, z, ..] = self.palette[shade];
                self.palette[i] = doubled(blend([r, g, b], [x, y, z], 0.65));
            }
        }
        if self.lit {
            self.palette[24] = doubled(rgb(0xed914d));
            self.palette[25] = doubled(rgb(0xffd47a));
        }
        self.compose(sky.sun_elevation >= 0. && !wet(c) && !c.fog);
    }

    fn compose(&mut self, clouds: bool) {
        let live = self.conditions.is_some();
        let c = self.conditions.unwrap_or_default();
        let p = &mut self.backdrop;
        if clouds {
            for (i, &src) in CLOUDS.iter().enumerate() {
                if src != 255 {
                    p[50 * WIDTH + i] = src;
                }
            }
        }
        for (i, &src) in SQUARE.iter().enumerate() {
            if src == 255 {
                continue;
            }
            let x = i % WIDTH;
            let y = 66 + i / WIDTH;
            let mut ink = if live { WEATHER_INK[src as usize] } else { src };
            if c.fog && (108..181).contains(&x) && y < 127 {
                ink = match ink {
                    6..=8 | 13 | 14 => 9,
                    _ => 10,
                };
            }
            if self.lit {
                if src == 24 && (y >= 129 || (100..188).contains(&x)) {
                    ink = 23;
                }
                // Selected upper flats and the shaded shop transoms. Check the
                // glass ink too, so trees, awnings and mullions stay in front.
                if src == 9
                    && ((x < 49 && y < 101 && (x / 10).is_multiple_of(2))
                        || (x >= 188
                            && (96..114).contains(&y)
                            && (x / 9 + y / 11).is_multiple_of(3)))
                {
                    ink = 24;
                }
                if src == 8
                    && ((x < 48 && (112..119).contains(&y))
                        || ((194..231).contains(&x) && (123..131).contains(&y)))
                {
                    ink = if y == 115 || y == 124 { 25 } else { 24 };
                }
            }
            if (c.frozen || c.precipitation == Precipitation::Snow) && y >= 114 {
                ink = match src {
                    30 | 31 => {
                        if self.lit {
                            11
                        } else {
                            LIGHT
                        }
                    }
                    29 | 27 => HAZE,
                    28 => 10,
                    _ => ink,
                };
            }
            p[y * WIDTH + x] = ink;
        }
        for (i, &src) in MONUMENT.iter().enumerate() {
            if src != 255 {
                p[(41 + i / 61) * WIDTH + 53 + i % 61] =
                    if live { WEATHER_INK[src as usize] } else { src };
            }
        }
        if self.lit {
            for (x, top) in [(36, 102), (104, 108), (184, 108), (227, 104)] {
                for y in top + 1..=top + 4 {
                    run(p, x - 2, y, 5, 24);
                    if y == top + 2 || y == top + 3 {
                        run(p, x - 1, y, 3, 25);
                        dot(p, x, y, LIGHT);
                        dot(p, x - 3, y, 23);
                        dot(p, x + 3, y, 23);
                    } else {
                        dot(p, x, y, 25);
                    }
                }
            }
        }
        if c.frozen || c.precipitation == Precipitation::Snow {
            snow_cover(p, if self.lit { 11 } else { LIGHT });
        }
    }

    pub fn draw(&mut self, phase: f64) {
        assert!(phase.is_finite());
        let phase = phase.rem_euclid(TAU);
        let p = &mut self.pixels;
        p.copy_from_slice(&self.backdrop);
        if self.season == Season::Christmas {
            for x in [62, 246] {
                for (dx, y) in [
                    (-3, 101),
                    (0, 103),
                    (4, 104),
                    (7, 106),
                    (-7, 108),
                    (-3, 110),
                    (1, 112),
                    (6, 113),
                    (-4, 116),
                ] {
                    dot(p, x + dx, y, 25);
                }
            }
        }
        if let Some(c) = self.conditions {
            let tick = (phase / TAU * 192.0) as usize;
            if (self.lit || c.chilly || c.frozen) && !wet(c) && c.wind < 12.0 {
                chimney_smoke(p, tick, c.wind);
            }
            if c.frozen || wet(c) {
                reflections(p, c, tick);
            } else if !self.lit
                && c.precipitation == Precipitation::None
                && !c.thunder
                && c.wind < 12.0
            {
                pedestrians(p, tick);
            }
            draw_air_weather(p, c, phase);
        }
        if let Some(hud) = &self.hud {
            hud.draw(p);
        }
    }

    pub fn write_rgba(&self, out: &mut [u8]) {
        write_rgba(&self.pixels, &self.palette, out);
    }

    pub fn write_rgba_2x(&self, out: &mut [u8]) {
        write_rgba_2x(&self.pixels, &self.palette, out);
    }
}

fn wet(c: Conditions) -> bool {
    matches!(c.precipitation, Precipitation::Rain | Precipitation::Sleet)
}

impl Scene for Munkegata {
    fn set_season(&mut self, season: Season) {
        Munkegata::set_season(self, season);
    }

    fn set_hud(&mut self, hud: Hud) {
        Munkegata::set_hud(self, hud);
    }

    fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        Munkegata::set_weather(self, sky, conditions);
    }

    fn panel_theme(&self) -> PanelTheme {
        Munkegata::panel_theme(self)
    }

    fn draw(&mut self, phase: f64) {
        Munkegata::draw(self, phase);
    }

    fn write_rgba(&self, out: &mut [u8]) {
        Munkegata::write_rgba(self, out);
    }

    fn write_rgba_2x(&self, out: &mut [u8]) {
        Munkegata::write_rgba_2x(self, out);
    }
}

// Each depression sees a different skyline at its far lip. Foreshorten the
// tall column more than the nearer shop fronts. All sources are above y=140,
// so the reflection never feeds back into itself or samples airborne drops.
fn reflected_row(x: usize, y: usize) -> usize {
    match x {
        61..=104 => 139 - y.saturating_sub(156) * 3,
        120..=169 => 116 - y.saturating_sub(142) * 5 / 2,
        170..=203 => 126 - (y - 140) * 2,
        _ => 138 - (y - 140) * 3 / 2,
    }
}

fn reflections(p: &mut Canvas, c: Conditions, tick: usize) {
    for (i, &water) in POOLS.iter().enumerate() {
        if water == 0 {
            continue;
        }
        let x = i % WIDTH;
        let y = 140 + i / WIDTH;
        let top = i < WIDTH || POOLS[i - WIDTH] == 0;
        let bottom = POOLS.get(i + WIDTH) != Some(&1);
        let grain = noise(y * 11 + x / 11);
        let ink = if c.frozen {
            // Long, motionless slashes of reflected sky under a frosted rim.
            if top || (x + 3 * y) % 59 < 2 {
                LIGHT
            } else if bottom || grain.is_multiple_of(7) {
                10
            } else if (x + 3 * y) % 59 < 9 {
                3
            } else {
                2
            }
        } else {
            let sy = reflected_row(x, y);
            let wave = (tick / 2 + grain % 24) % 24;
            let dx = match wave {
                0..=2 => -1,
                11..=13 => 1,
                _ => 0,
            };
            let sx = x.saturating_add_signed(dx).min(WIDTH - 1);
            let sample = p[sy * WIDTH + sx];
            let reflected = match sample {
                0..=5 | LIGHT => 11,
                6 | 7 | 14 => 7,
                8 | 13 | 20 => 8,
                9 | 12 | 16 | 18 => 9,
                21..=23 => 20,
                24 | 25 => 24,
                _ => 10,
            };
            // Break the four lantern reflections into vertical strings of
            // gold, widening and brightening around the mirrored glass.
            let (lamp, center) = match x {
                0..=60 => (36, 174),
                61..=144 => (104, 152),
                145..=204 => (184, 153),
                _ => (227, 166),
            };
            let d = y.abs_diff(center);
            let shimmer = (tick / 3 + noise(y + lamp)) % 16;
            if d < 18
                && sx.abs_diff(lamp) <= usize::from(d < 11) + usize::from(shimmer < 3)
                && shimmer < 14
            {
                if d < 6 && shimmer < 11 { 25 } else { 24 }
            } else if top && !grain.is_multiple_of(3) {
                HAZE
            } else if bottom {
                8
            } else {
                reflected
            }
        };
        p[140 * WIDTH + i] = ink;
    }
    if c.frozen {
        return;
    }
    // Rain impacts spread into broken ellipses, clipped to the wet pixels.
    for n in 0..(30 + (c.intensity * 90.0) as usize) {
        let t = (tick + n * 7) % 192;
        let seed = n * 12 + t / 16;
        let x = 5 + noise(700 + seed) % 246;
        let y = 2 + noise(3000 + seed) % 46;
        let at = y * WIDTH + x;
        if POOLS[at] == 0 {
            continue;
        }
        let age = t % 16;
        let r = age / 3;
        // Refract a narrow strip across the expanding ring before painting
        // the highlights. Always read the adjacent row inside this pool.
        if r >= 2 {
            for j in at - r + 1..at + r {
                if POOLS[j] == 1 && POOLS[j - WIDTH] == 1 {
                    p[140 * WIDTH + j] = p[139 * WIDTH + j];
                }
            }
        }
        let mut mark = |j| {
            if POOLS[j] == 1 {
                p[140 * WIDTH + j] = if age < 3 {
                    LIGHT
                } else if age < 9 {
                    FALL
                } else {
                    10
                };
            }
        };
        mark(at - r);
        mark(at + r);
        if r > 1 {
            for j in at + 1 - r..at + r - 1 {
                mark(j + WIDTH);
            }
            mark(at - WIDTH);
        }
    }
}

fn snow_cover(p: &mut Canvas, snow: u8) {
    for (x, y, w) in [
        (0, 72, 42),
        (190, 77, 66),
        (71, 73, 25),
        (73, 128, 21),
        (193, 112, 37),
        (0, 108, 35),
        (184, 90, 69),
        (122, 97, 11),
        (96, 89, 10),
        (150, 95, 16),
        (8, 130, 15),
        (38, 129, 15),
        (230, 136, 15),
        (0, 133, 7),
        (24, 131, 10),
        (51, 130, 10),
        (247, 137, 9),
        (33, 102, 7),
        (101, 108, 7),
        (181, 108, 7),
        (224, 104, 7),
        (66, 141, 10),
        (91, 141, 11),
        (54, 145, 13),
        (101, 145, 10),
        (70, 147, 18),
        (1, 142, 27),
        (25, 141, 17),
        (38, 139, 18),
        (201, 137, 22),
        (239, 145, 17),
    ] {
        run(p, x, y, w, snow);
    }
    for y in 94..118 {
        for x in 0..WIDTH {
            let i = y * WIDTH + x;
            if p[i] == 18 && p[i - WIDTH] != 18 && !noise(x / 4 + y).is_multiple_of(3) {
                p[i] = snow;
            }
        }
    }
}

// Stagger the wisps so they rise in whole pixels without moving in lockstep.
fn chimney_smoke(p: &mut Canvas, tick: usize, wind: f32) {
    for offset in [0, 13, 26, 39, 52] {
        let age = ((tick + offset) % 64) as i32;
        let y = 65 - age / 4;
        let x = 32 + age * (3 + wind as i32) / 48 + [0, 1, 0, -1][age as usize / 16];
        let width = 1 + (32 - (age - 32).abs()) / 10;
        run(p, x - width / 2, y, width, HAZE);
        if width > 2 {
            run(p, x, y - 1, width - 1, HAZE);
        }
    }
}

fn pedestrians(p: &mut Canvas, tick: usize) {
    // Two crossing paths entirely in front of the lowest granite step (152).
    // Both wrap off canvas. Scale stride, height and contact shadow with depth.
    for (offset, dir, coat, shade) in [(42, 1, 21, 20), (55, 1, 12, 13), (32, -1, 24, 23)] {
        let t = ((tick + offset) % 192) as i32;
        let progress = t * 3 / 2;
        let x = if dir == 1 {
            progress - 16
        } else {
            271 - progress
        };
        let y = if dir == 1 {
            158 + progress / 24
        } else {
            183 - progress / 22
        };
        let leg = (y - 117) / 5;
        let step = if dir == 1 { 6 } else { 8 };
        let bob = i32::from((t % step - step / 2).abs() < 2);
        let hip = y - leg + 1 - bob;
        let neck = hip - leg + 1;
        run(p, x - 4, y, leg + 6, 17);
        run(p, x + 2, y + 1, leg, 17);
        // During the stance half of each cycle subtract exactly the distance
        // travelled, planting the boot. Bend the free knee on the return.
        let mut arm = 0;
        for side in [0, 1] {
            let gait = (t + side * step) % (2 * step);
            let reach = step * 3 / 4 - (progress - (t - gait) * 3 / 2);
            let swing = if gait <= step {
                reach
            } else {
                -reach - step * 3 / 2
            };
            let lift = if gait > step {
                2 - i32::from((gait - step * 3 / 2).abs() > 1)
            } else {
                0
            };
            let shin = y - hip - lift;
            let knee = swing / 2 + lift;
            for j in 0..=shin {
                let dx = if j * 2 <= shin {
                    knee * j * 2 / shin
                } else {
                    knee + (swing - knee) * (j * 2 - shin) / shin
                };
                run(
                    p,
                    x - 1 + dir * dx,
                    hip + j,
                    2,
                    if side == 0 { 6 } else { 7 },
                );
            }
            run(p, x + dir * swing - 1 + dir, y - lift, 3, 6);
            arm = -dir * swing * 2 / 3;
        }
        let w = leg / 3;
        for j in 0..leg {
            let half = w + i32::from(j > leg - 3) - i32::from(j == 0);
            run(p, x - half, neck + j, half * 2 + 1, shade);
            run(p, x - half + 1, neck + j, half * 2 - 1, coat);
            if j > 0 {
                run(
                    p,
                    x - 1 + arm * j / leg,
                    neck + j,
                    2,
                    if j == leg - 1 { 26 } else { shade },
                );
            }
        }
        run(p, x - w, neck, 2 * w + 1, if dir == 1 { 24 } else { 21 });
        for j in 1..=w + 3 {
            let half = w - i32::from(j == w + 3 || j == 1);
            run(p, x - half, neck - j, half * 2 + 1, 6);
            if j <= w + 1 {
                run(p, x + dir - w / 2, neck - j, w, 26);
            }
        }
        if coat == 12 {
            run(p, x - w - 1, neck - 4, 2, 6);
        }
        if dir == -1 {
            dot(p, x - 2, neck - 3, 6);
            dot(p, x - 3, neck - 2, 26);
            run(p, x - w - 1, neck - w - 2, 2 * w + 2, 21);
            run(p, x - 2, neck - w - 3, 5, 20);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sky(elevation: f64) -> Sky {
        Sky {
            sun_elevation: elevation,
            sun_hour_angle: 12.0,
            moon_elevation: 20.0,
            moon_hour_angle: 17.0,
            moon_phase: 0.36,
        }
    }

    #[test]
    fn weather_states_are_indexed_repeatable_and_loop() {
        use Precipitation::*;
        let mut scene = Munkegata::default();
        for (elevation, precipitation, frozen, fog) in [
            (26., None, false, false),
            (2., None, false, false),
            (-18., None, false, false),
            (18., None, false, true),
            (12., Rain, false, false),
            (-18., Rain, false, false),
            (5., Sleet, false, false),
            (8., Snow, false, false),
            (8., None, true, false),
            (-18., Snow, true, false),
        ] {
            scene.set_weather(
                sky(elevation),
                Conditions {
                    precipitation,
                    frozen,
                    fog,
                    intensity: 0.75,
                    ..Conditions::default()
                },
            );
            scene.draw(0.0);
            let first = scene.pixels;
            assert!(first.iter().all(|&ink| ink < 32));
            scene.draw(1.0);
            assert!(scene.pixels != first);
            if frozen && precipitation == None {
                assert!(scene.pixels[140 * WIDTH..] == first[140 * WIDTH..]);
            }
            scene.draw(TAU);
            assert!(scene.pixels == first);
        }
    }

    #[test]
    fn rain_mirrors_the_scene_only_inside_pools_and_ice_is_still() {
        let rain = Conditions {
            precipitation: Precipitation::Rain,
            ..Conditions::default()
        };
        let mut scene = Munkegata::default();
        scene.set_weather(sky(-18.), rain);
        let mut first = scene.backdrop;
        reflections(&mut first, rain, 0);
        let mut later = scene.backdrop;
        reflections(&mut later, rain, 12);
        assert!(first != later);
        for (i, &mask) in POOLS.iter().enumerate() {
            if mask == 0 {
                assert_eq!(first[140 * WIDTH + i], scene.backdrop[140 * WIDTH + i]);
            }
        }
        for x in [36, 104, 184, 227] {
            assert!((150..185).any(|y| matches!(first[y * WIDTH + x], 24 | 25)));
        }
        // Replace the spire with a dark horizontal bar. Its image must move
        // towards the viewer as the bar moves up the sky.
        let bar = |top| {
            let mut image = [2; WIDTH * HEIGHT];
            image[top * WIDTH..(top + 9) * WIDTH].fill(6);
            reflections(&mut image, rain, 0);
            (144..164).find(|&y| image[y * WIDTH + 145] == 7).unwrap()
        };
        assert!(bar(70) > bar(94));
        let ice = Conditions {
            frozen: true,
            ..rain
        };
        reflections(&mut first, ice, 0);
        reflections(&mut later, ice, 12);
        assert!(first == later);
    }

    #[test]
    fn fog_preserves_monument_and_season_is_reversible() {
        let mut scene = Munkegata::default();
        scene.set_weather(
            sky(16.),
            Conditions {
                fog: true,
                ..Conditions::default()
            },
        );
        scene.draw(0.);
        assert_eq!(scene.pixels[76 * WIDTH + 145], HAZE);
        assert_eq!(scene.pixels[76 * WIDTH + 83], 6);
        assert_eq!(scene.pixels[104 * WIDTH + 36], LIGHT);
        assert_eq!(scene.pixels[115 * WIDTH + 12], 25);
        let plain = scene.pixels;
        scene.set_season(Season::Christmas);
        scene.draw(0.);
        assert!(scene.pixels != plain);
        scene.set_season(Season::Plain);
        scene.draw(0.);
        assert!(scene.pixels == plain);
    }
}
