//! Indexed 256×190 Tjern (forest tarn) landscape scene.

use crate::effects::{
    PaletteAnchors, WaterSpec, WeatherLook, apply_sky_and_palette, dot, draw_air_weather,
    draw_frozen_surface, draw_glints, draw_water_reflection, draw_water_weather, run, write_rgba,
    write_rgba_2x,
};
use crate::weather::{Conditions, Precipitation, Sky};
use crate::{HEIGHT, Hud, PanelTheme, Scene, Season, WIDTH};

const HORIZON: usize = 123;
const SKYLINE: &[u8; WIDTH * HORIZON] = include_bytes!("../../../assets/tjern/skyline.idx");
const CLEAR_SKYLINE: &[u8; WIDTH * HORIZON] =
    include_bytes!("../../../assets/tjern/skyline-no-moon.idx");
const FOREGROUND: &[u8; WIDTH * HEIGHT] = include_bytes!("../../../assets/tjern/foreground.idx");
const PALETTE: &[u8; 27 * 3] = include_bytes!("../../../assets/tjern/palette.rgb");
const AMBER: u8 = 23; // Unused in Tjern artwork; reserved for optional Christmas lights.

const REF_RGBA: [[u8; 4]; 27] = {
    let mut colors = [[255; 4]; 27];
    let mut i = 0;
    while i < colors.len() {
        colors[i] = [PALETTE[3 * i], PALETTE[3 * i + 1], PALETTE[3 * i + 2], 255];
        i += 1;
    }
    colors
};
const DOUBLED_REF_RGBA: [[u8; 8]; 32] = {
    let mut colors = [[255; 8]; 32];
    let mut i = 0;
    while i < REF_RGBA.len() {
        let [r, g, b, a] = REF_RGBA[i];
        colors[i] = [r, g, b, a, r, g, b, a];
        i += 1;
    }
    colors
};

const DAY_HEX: [u32; 27] = [
    0x589ec2, 0x6badcc, 0x7ebdd3, 0x94ccd8, 0xaad9da, 0xbfe3db, 0xd4ecdc, 0xe3f1df, 0xf2f4e8,
    0xdce5d8, 0xf7f5e2, 0xfff5cb, 0x4b7470, 0x3b635e, 0x2c4e4a, 0x1e3c38, 0x1a332d, 0x132420,
    0x3a5c4c, 0x467659, 0x5d9468, 0x7eb27b, 0x92be83, 0xb8cf8a, 0xf8e991, 0x5c8496, 0x7aa0ad,
];
const DAY_RGBA: [[u8; 4]; 27] = {
    let mut colors = [[255; 4]; 27];
    let mut i = 0;
    while i < colors.len() {
        let c = DAY_HEX[i];
        colors[i] = [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255];
        i += 1;
    }
    colors
};
const DAWN: [u32; 27] = [
    0x5b7aa1, 0x718cac, 0x899db4, 0xa8adb8, 0xc7b8b6, 0xdfb9ae, 0xebc4ae, 0xf4d4b9, 0xf5e5ce,
    0xd5cec6, 0xf5e8cf, 0xffe4b0, 0x475e75, 0x364b60, 0x283a4d, 0x1c2b3c, 0x17242d, 0x101a23,
    0x334d4c, 0x3f6458, 0x537f67, 0x6f997a, 0x85a882, 0xb4c783, 0xf8e991, 0x55728c, 0x708ba0,
];
const SUNSET: [u32; 27] = [
    0x5b517f, 0x765f8a, 0x936e91, 0xb37e93, 0xd09290, 0xe4a78c, 0xf2bc92, 0xf9d1a0, 0xf8e2be,
    0xd6c3ba, 0xf8e2c4, 0xffdf9e, 0x4a4569, 0x393857, 0x2a2c47, 0x1e2138, 0x171a2b, 0x101322,
    0x36434a, 0x425655, 0x587163, 0x778d75, 0x8f9e7f, 0xb4c783, 0xf8e991, 0x545478, 0x726a8b,
];
const BLUE: [u32; 27] = [
    0x1e2c52, 0x263661, 0x30436f, 0x3c527d, 0x49638b, 0x587699, 0x6c8ba4, 0x84a5b0, 0xa3c0bf,
    0xb8d0c7, 0xe2e7cf, 0xfff3ce, 0x2b4363, 0x213654, 0x182b45, 0x122238, 0x0e192c, 0x0a1324,
    0x234454, 0x2c5a69, 0x3a727d, 0x508c8c, 0x72aa93, 0xb4c783, 0xf8e991, 0x416080, 0x577591,
];
const NIGHT: [u32; 27] = [
    0x101930, 0x14203d, 0x19294b, 0x20355b, 0x294367, 0x335479, 0x426889, 0x56859a, 0x7ca6ad,
    0xabcac2, 0xe0e7ce, 0xfff3ce, 0x233c58, 0x192f49, 0x12263f, 0x0e1e33, 0x0a1628, 0x081222,
    0x1d3c4d, 0x255061, 0x306574, 0x447f83, 0x6ca28f, 0xb4c783, 0xf8e991, 0x385675, 0x4b6884,
];

const ANCHORS: PaletteAnchors = PaletteAnchors {
    day_rgba: &DAY_RGBA,
    dawn: &DAWN,
    sunset: &SUNSET,
    blue: &BLUE,
    night: &NIGHT,
    fog_strong: |i| matches!(i, 6..=7 | 12..=15),
    frost: |i| matches!(i, 12..=15 | 18..=21),
    sun_ink: 11,
    cloud_a: 0,
    cloud_b: 6,
    cloud_edge_a: 3,
};

const REFLECTIONS: [[u8; 27]; 4] = {
    let bands = [5, 4, 3, 2];
    let mut colors = [[0; 27]; 4];
    let mut i = 0;
    while i < bands.len() {
        colors[i] = [bands[i]; 27];
        colors[i][6] = 5;
        colors[i][7] = 6;
        colors[i][12] = 4;
        colors[i][13] = 3;
        colors[i][15] = 14;
        i += 1;
    }
    colors
};

const GLINTS: [(usize, usize, isize); 21] = [
    (1, 9, 0),
    (2, 6, -1),
    (4, 12, 1),
    (6, 7, -2),
    (7, 4, 4),
    (9, 9, 0),
    (12, 6, 3),
    (13, 5, -4),
    (16, 12, 1),
    (19, 7, -3),
    (21, 4, 5),
    (24, 10, 1),
    (27, 4, -6),
    (28, 8, 2),
    (32, 13, -1),
    (36, 5, 5),
    (39, 8, -5),
    (43, 12, 2),
    (48, 6, -1),
    (54, 8, 6),
    (61, 4, -7),
];

const WATER: WaterSpec = WaterSpec {
    horizon: HORIZON,
    band_for_depth: |z| match z {
        0..9 => 0,
        9..27 => 1,
        27..48 => 2,
        _ => 3,
    },
    reflections: &REFLECTIONS,
    glints: &GLINTS,
    sun_glint_pale: 8,
    sun_glint_bright: 10,
    moon_glint_pale: 8,
    moon_glint_bright: 10,
};

const STARS: [(usize, usize); 21] = [
    (39, 27),
    (57, 18),
    (73, 10),
    (80, 27),
    (93, 39),
    (101, 23),
    (104, 14),
    (117, 34),
    (128, 8),
    (136, 22),
    (155, 15),
    (171, 31),
    (183, 24),
    (197, 8),
    (202, 38),
    (218, 20),
    (72, 45),
    (55, 39),
    (109, 54),
    (156, 40),
    (178, 49),
];

const FIREFLIES: [(i32, i32); 9] = [
    (48, 110),
    (59, 129),
    (76, 139),
    (98, 133),
    (54, 151),
    (172, 115),
    (202, 135),
    (219, 142),
    (184, 148),
];

// Warm lights draped along the crooked pine's trunk and lower boughs (only visible in Christmas season).
const CHRISTMAS_LIGHTS: [(usize, usize); 18] = [
    // Small star near the upper-left bough tip.
    (52, 22),
    (51, 23),
    (52, 23),
    (53, 23),
    (52, 24),
    // String along the lower boughs and trunk.
    (34, 62),
    (40, 56),
    (46, 52),
    (52, 48),
    (58, 44),
    (30, 44),
    (36, 38),
    (42, 33),
    (48, 29),
    (26, 78),
    (24, 96),
    (28, 110),
    (34, 122),
];

// 28×23 roe buck silhouettes with antlers on the frozen tarn.
// Legend: '.' transparent, 'D' dark outline/antlers/legs (17), 'B' body (16),
//         'H' back/neck highlight (18), 'W' white rump/tail patch (8), 's' ice shadow (14).
const DEER_ALERT: [&str; 23] = [
    ".................D...D......",
    "..................D.D..D....",
    "..................DD.DD.....",
    "...................D.D......",
    "................DD.DDD......",
    ".................DDBBBD.....",
    "..................DBBBBBD...",
    "..................DBBBBB....",
    ".................DHBB.......",
    "................DHBBB.......",
    "...............DHBBBB.......",
    "....W..HHHHHHHHBBBBBB.......",
    "...WWBBBBBBBBBBBBBBBB.......",
    "...WBBBBBBBBBBBBBBBBB.......",
    "....BBBBBBBBBBBBBBBB........",
    ".....BBBBBBBBBBBBBB.........",
    ".....DBB.DD....DDB..........",
    ".....DD..D.....D.D..........",
    "....DD...D.....D..D.........",
    "....D....D.....D..D.........",
    "....D....D.....D..D.........",
    "....D....D.....D..D.........",
    "...sssssssssssssssss........",
];

const DEER_STEP: [&str; 23] = [
    "..................D...D.....",
    "...................D.D..D...",
    "...................DD.DD....",
    "....................D.D.....",
    ".................DD.DDD.....",
    "..................DDBBBD....",
    "...................DBBBBBD..",
    "...................DBBBBB...",
    "..................DHBB......",
    ".................DHBBB......",
    "................DHBBBB......",
    "....W..HHHHHHHHBBBBBBB......",
    "...WWBBBBBBBBBBBBBBBBB......",
    "...WBBBBBBBBBBBBBBBBBB......",
    "....BBBBBBBBBBBBBBBBB.......",
    ".....BBBBBBBBBBBBBBB........",
    ".....DBB.DD....DD.BB........",
    ".....DD..D.....D...DD.......",
    "....DD...D.....D....D.......",
    "....D....D.....D....D.......",
    "....D....D.....D............",
    "....D....D.....D............",
    "...sssssssssssssssss........",
];

const DEER_LOWERING: [&str; 23] = [
    "............................",
    "............................",
    "............................",
    "....................D..D....",
    ".....................DD..D..",
    ".....................D.DD...",
    "..................DD.DDD....",
    "...................DDBBBD...",
    "..................DHBBBBBD..",
    "................DDHBBBBBB...",
    "...............DHBBBBBB.....",
    "....W..HHHHHHHHBBBBBB.......",
    "...WWBBBBBBBBBBBBBBBB.......",
    "...WBBBBBBBBBBBBBBBBB.......",
    "....BBBBBBBBBBBBBBBB........",
    ".....BBBBBBBBBBBBBB.........",
    ".....DBB.DD....DDB..........",
    ".....DD..D.....D.D..........",
    "....DD...D.....D..D.........",
    "....D....D.....D..D.........",
    "....D....D.....D..D.........",
    "....D....D.....D..D.........",
    "...sssssssssssssssss........",
];

const DEER_GRAZING: [&str; 23] = [
    "............................",
    "............................",
    "............................",
    "............................",
    "............................",
    "............................",
    "............................",
    "............................",
    "............................",
    "............................",
    "............................",
    "....W..HHHHHHHHBBB..........",
    "...WWBBBBBBBBBBBBBB.........",
    "...WBBBBBBBBBBBBBBBB........",
    "....BBBBBBBBBBBBBBBBB.......",
    ".....BBBBBBBBBBBB..HBB......",
    ".....DBB.DD....D....HBB..D..",
    ".....DD..D.....D.....BBDD.D.",
    "....DD...D.....D.....DBBBD..",
    "....D....D.....D......DBBBD.",
    "....D....D.....D.......DBB..",
    "....D....D.....D............",
    "...sssssssssssssssss........",
];

fn draw_roe_deer(pixels: &mut [u8], phase: f64) {
    // Smooth, calm 9.6s cycle: alert -> small cautious step -> lowering head -> sniffing ice -> alert.
    let step = (phase / std::f64::consts::TAU * 16.0) as usize % 16;
    let (frame, dx) = match step {
        0..=3 => (&DEER_ALERT, 0i32),
        4..=5 => (&DEER_STEP, 1),
        6..=7 => (&DEER_ALERT, 1),
        8 => (&DEER_LOWERING, 1),
        9..=12 => (&DEER_GRAZING, 1),
        13 => (&DEER_LOWERING, 1),
        14 => (&DEER_STEP, 0),
        _ => (&DEER_ALERT, 0),
    };
    let x0 = 112 + dx;
    let y0 = 130;
    for (row, line) in frame.iter().enumerate() {
        for (col, ch) in line.bytes().enumerate() {
            let ink = match ch {
                b'D' => 17,
                b'B' => 16,
                b'H' => 18,
                b'W' => 8,
                b's' => 14,
                _ => continue,
            };
            dot(pixels, x0 + col as i32, y0 + row as i32, ink);
        }
    }
}

// Calm-day swimming duck pair on the unfrozen forest tarn (facing right; mirrored when going left).
const DUCK_DRAKE: [&str; 6] = [
    ".....DD..",
    "....DDDB.",
    "....WR...",
    ".BBBBBB..",
    "..BBBB...",
    "ww.......",
];
const DUCK_HEN: [&str; 5] = ["....BB.", "...BBb.", ".HBBBB.", "..BBB..", "w......"];

fn draw_duck(pixels: &mut [u8], cx: i32, cy: i32, facing_right: bool, sprite: &[&str]) {
    let w = sprite[0].len() as i32;
    let h = sprite.len() as i32;
    let x0 = cx - w / 2;
    let y0 = cy - h + 1;
    for (row, line) in sprite.iter().enumerate() {
        for (col, ch) in line.bytes().enumerate() {
            let ink = match ch {
                b'D' => 17,
                b'B' => 16,
                b'H' | b'R' => 18,
                b'W' | b'w' => 8,
                b'b' => 10,
                _ => continue,
            };
            let px = if facing_right {
                x0 + col as i32
            } else {
                x0 + (w - 1 - col as i32)
            };
            dot(pixels, px, y0 + row as i32, ink);
        }
    }
}

fn draw_ducks(pixels: &mut [u8], phase: f64) {
    let p1 = phase + 0.3;
    let x1 = 128 + (16.0 * p1.sin()).round_ties_even() as i32;
    let y1 = 144 + (1.5 * (2.0 * p1).sin()).round_ties_even() as i32;
    draw_duck(pixels, x1, y1, p1.cos() >= 0.0, &DUCK_DRAKE);

    let p2 = phase - 0.15;
    let x2 = 128 + (16.0 * p2.sin()).round_ties_even() as i32;
    let y2 = 140 + (1.5 * (2.0 * p2).sin()).round_ties_even() as i32;
    draw_duck(pixels, x2, y2, p2.cos() >= 0.0, &DUCK_HEN);
}

/// Reusable Tjern frame storage; drawing and RGBA conversion do not allocate.
pub struct Tjern {
    skyline: [u8; WIDTH * HORIZON],
    pixels: [u8; WIDTH * HEIGHT],
    palette: [[u8; 8]; 32],
    base_amber: [u8; 8],
    look: Option<WeatherLook>,
    sun_elevation: f64,
    hud: Option<Hud>,
    season: Season,
}

impl Default for Tjern {
    fn default() -> Self {
        let mut frame = Self {
            skyline: *SKYLINE,
            pixels: [0; WIDTH * HEIGHT],
            palette: DOUBLED_REF_RGBA,
            base_amber: DOUBLED_REF_RGBA[AMBER as usize],
            look: None,
            sun_elevation: -20.0,
            hud: None,
            season: Season::Plain,
        };
        frame.draw(0.0);
        frame
    }
}

impl Tjern {
    pub fn set_season(&mut self, season: Season) {
        self.season = season;
    }

    pub fn set_hud(&mut self, hud: Hud) {
        self.hud = Some(hud);
    }

    pub fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        self.sun_elevation = sky.sun_elevation;
        self.look = Some(apply_sky_and_palette(
            &ANCHORS,
            CLEAR_SKYLINE,
            HORIZON,
            8,
            sky,
            conditions,
            &mut self.skyline,
            &mut self.palette,
            self.hud.as_ref().map(Hud::sky_gap),
        ));
        self.base_amber = self.palette[AMBER as usize];
    }

    pub fn panel_theme(&self) -> PanelTheme {
        PanelTheme::from_palette_indices(&self.palette, 0, 6, 4)
    }

    pub fn draw(&mut self, phase: f64) {
        assert!(phase.is_finite());
        let phase = phase.rem_euclid(std::f64::consts::TAU);
        let (sky, water) = self.pixels.split_at_mut(WIDTH * HORIZON);
        sky.copy_from_slice(&self.skyline);

        // Twinkling stars in reference mode (and on clear nights in weather mode).
        let show_ref_stars = self.look.is_none();
        if show_ref_stars {
            for (i, &(x, y)) in STARS.iter().enumerate() {
                let ink = if (phase + i as f64 * 4.0).sin() > 0.65 {
                    8
                } else {
                    6
                };
                sky[y * WIDTH + x] = ink;
            }
        }

        let frozen = self
            .look
            .as_ref()
            .is_some_and(|look| look.conditions.frozen);
        if frozen {
            draw_frozen_surface(water, SKYLINE, &WATER, 7, 6, 5);
        } else {
            draw_water_reflection(water, SKYLINE, &WATER, phase);
            let glints = self
                .look
                .as_ref()
                .map_or(Some((138, false)), |look| look.glints);
            draw_glints(water, &WATER, phase, glints);
        }
        if let Some(look) = &self.look {
            draw_water_weather(&mut self.pixels, HORIZON, 6, look.conditions, phase);
        }

        for (dst, &src) in self.pixels.iter_mut().zip(FOREGROUND) {
            if src != 255 {
                *dst = src;
            }
        }

        if frozen {
            draw_roe_deer(&mut self.pixels, phase);
        } else if let Some(look) = &self.look
            && self.sun_elevation > -2.0
            && look.conditions.precipitation == Precipitation::None
            && !look.conditions.thunder
            && look.conditions.wind < 12.0
        {
            draw_ducks(&mut self.pixels, phase);
        }

        // Fireflies glow in reference mode and during calm, dry, unfrozen twilight/night.
        let show_fireflies = match &self.look {
            None => true,
            Some(look) => {
                !look.conditions.frozen
                    && self.sun_elevation < 2.0
                    && look.conditions.precipitation == Precipitation::None
                    && look.conditions.wind < 14.0
                    && !look.conditions.thunder
            }
        };
        if show_fireflies {
            for (i, &(x0, y0)) in FIREFLIES.iter().enumerate() {
                let p = phase + i as f64 * 2.35;
                let x = x0 + (2.0 * p.sin()).round_ties_even() as i32;
                let y = y0 + (2.0 * p).sin().round_ties_even() as i32;
                if p.sin() > 0.15 {
                    run(&mut self.pixels, x - 1, y, 3, 20);
                    dot(&mut self.pixels, x, y - 1, 20);
                    dot(&mut self.pixels, x, y + 1, 20);
                }
                dot(&mut self.pixels, x, y, if p.sin() > 0.0 { 24 } else { 21 });
            }
        }

        if self.season == Season::Christmas {
            self.palette[AMBER as usize] = [235, 170, 92, 255, 235, 170, 92, 255];
            for (x, y) in CHRISTMAS_LIGHTS {
                self.pixels[y * WIDTH + x] = AMBER;
            }
        } else {
            self.palette[AMBER as usize] = self.base_amber;
        }

        if let Some(look) = &self.look {
            draw_air_weather(&mut self.pixels, look.conditions, phase);
        }
        if let Some(hud) = &self.hud {
            hud.draw(&mut self.pixels);
        }
    }

    pub fn write_rgba(&self, out: &mut [u8]) {
        write_rgba(&self.pixels, &self.palette, out);
    }

    pub fn write_rgba_2x(&self, out: &mut [u8]) {
        write_rgba_2x(&self.pixels, &self.palette, out);
    }
}

impl Scene for Tjern {
    fn set_season(&mut self, season: Season) {
        Tjern::set_season(self, season);
    }

    fn set_hud(&mut self, hud: Hud) {
        Tjern::set_hud(self, hud);
    }

    fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        Tjern::set_weather(self, sky, conditions);
    }

    fn set_weather_with_ground(
        &mut self,
        sky: Sky,
        conditions: Conditions,
        ground: crate::GroundState,
    ) {
        self.set_weather(sky, conditions);
        crate::effects::tint_snow(&ANCHORS, &mut self.palette, sky, ground.coverage());
        self.base_amber = self.palette[AMBER as usize];
    }

    fn panel_theme(&self) -> PanelTheme {
        Tjern::panel_theme(self)
    }

    fn draw(&mut self, phase: f64) {
        Tjern::draw(self, phase);
    }

    fn write_rgba(&self, out: &mut [u8]) {
        Tjern::write_rgba(self, out);
    }

    fn write_rgba_2x(&self, out: &mut [u8]) {
        Tjern::write_rgba_2x(self, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tjern_weather_stays_within_32_colors_and_loops() {
        let mut tjern = Tjern::default();
        let sky = Sky {
            sun_elevation: -18.0,
            sun_hour_angle: 10.0,
            moon_elevation: 22.0,
            moon_hour_angle: 15.0,
            moon_phase: 0.45,
        };
        for precipitation in [
            Precipitation::None,
            Precipitation::Rain,
            Precipitation::Snow,
        ] {
            tjern.set_weather(
                sky,
                Conditions {
                    precipitation,
                    cloud: if precipitation == Precipitation::None {
                        0.1
                    } else {
                        0.9
                    },
                    ..Conditions::default()
                },
            );
            tjern.draw(0.0);
            let start = tjern.pixels.to_vec();
            assert!(start.iter().all(|&ink| ink < 32));
            tjern.draw(1.0);
            assert_ne!(tjern.pixels.as_slice(), start);
            tjern.draw(std::f64::consts::TAU);
            assert_eq!(tjern.pixels.as_slice(), start);
        }
    }
}
