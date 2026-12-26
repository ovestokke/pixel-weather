//! Indexed 256×190 Bryggene (Trondheim wharves along Nidelva) landscape scene.

use crate::effects::{
    CLOUD_EDGE, HAZE, LIGHT, PaletteAnchors, WeatherLook, apply_sky_and_palette, dot,
    draw_air_weather, draw_water_weather, noise, write_rgba, write_rgba_2x,
};
use crate::weather::{Conditions, Precipitation, Sky};
use crate::{HEIGHT, Hud, PanelTheme, Scene, Season, WIDTH};

const HORIZON: usize = 126;
const BACKDROP_HEIGHT: usize = 146;
const BACKDROP: &[u8; WIDTH * BACKDROP_HEIGHT] =
    include_bytes!("../../../assets/bryggene/backdrop.idx");
const BACKDROP_WEATHER: &[u8; WIDTH * BACKDROP_HEIGHT] =
    include_bytes!("../../../assets/bryggene/backdrop-weather.idx");
const WATER_STREAKS: &[u8; WIDTH * (HEIGHT - HORIZON)] =
    include_bytes!("../../../assets/bryggene/water-streaks.idx");
const QUAY: &[u8; WIDTH * (HEIGHT - HORIZON)] = include_bytes!("../../../assets/bryggene/quay.idx");
const PALETTE: &[u8; 32 * 3] = include_bytes!("../../../assets/bryggene/palette.rgb");

const REF_RGBA: [[u8; 4]; 32] = {
    let mut colors = [[255; 4]; 32];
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

// 27-color weather anchors (0..26). Slots 27..31 remain free for weather and HUD.
// Indices 7 and 8 are warehouse windows: cool glass in daylight, warm lit windows at dusk/night.
const DAY_HEX: [u32; 27] = [
    0x5d9ac0, 0x73aecb, 0x8bc1d4, 0xa8d3da, 0xc3e1dc, 0xdcead9, 0xfff0c4, 0x4f647c, 0x6f859c,
    0x7898a8, 0x5c7e90, 0x45667a, 0x365265, 0x2b4154, 0x233443, 0x1a2634, 0x894142, 0xb85249,
    0xd76c52, 0xe89468, 0xe2a85b, 0xc68553, 0x677996, 0x4b5a76, 0x8c6876, 0x654552, 0x3b4d63,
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
    0x617ca3, 0x7e91af, 0x9fa3b5, 0xc5afb2, 0xdfbaa7, 0xf2c8a4, 0xffe0ad, 0xfae0aa, 0xfff1c4,
    0x887f96, 0x6a6a85, 0x505672, 0x3c445d, 0x2f374e, 0x232a3e, 0x1a2033, 0x82454c, 0xb1554e,
    0xd16a54, 0xe98f66, 0xebb06c, 0xc48058, 0x676d8d, 0x4a5172, 0x8a6173, 0x5f4258, 0x394059,
];
// SUNSET matches the reference Bryggene twilight mood on indices 0..26.
const SUNSET: [u32; 27] = [
    0x635985, 0x82658e, 0xa47491, 0xc6828c, 0xe69589, 0xf6ad86, 0xffc78d, 0xffde9d, 0xfff1be,
    0x97627a, 0x754f70, 0x574262, 0x403453, 0x302a47, 0x24233d, 0x1c1d34, 0x773c4c, 0xaa4c4a,
    0xce604f, 0xeb865e, 0xf4b369, 0xc07a54, 0x686084, 0x49446a, 0x86536a, 0x5a3854, 0x383553,
];
const BLUE: [u32; 27] = [
    0x242d56, 0x323b66, 0x464872, 0x5e587d, 0x7a6a86, 0x987d8b, 0xbe9b8c, 0xf6cf8a, 0xffe8ae,
    0x595171, 0x464363, 0x363656, 0x2a2b48, 0x21233c, 0x191c32, 0x131629, 0x542f40, 0x763b42,
    0x924a48, 0xb06652, 0xc28a58, 0x8c5b48, 0x48496c, 0x343757, 0x5e425b, 0x412d45, 0x272a44,
];
const NIGHT: [u32; 27] = [
    0x11172f, 0x18213d, 0x212d4b, 0x2c3a59, 0x3a4867, 0x4b5978, 0x67758e, 0xf2c276, 0xffe4a4,
    0x333c59, 0x28324c, 0x202840, 0x182036, 0x131a2d, 0x0e1425, 0x0a101e, 0x382332, 0x522d36,
    0x68393c, 0x824e45, 0x946a4a, 0x69463c, 0x2e3551, 0x212740, 0x3f3046, 0x2b2136, 0x192035,
];

const ANCHORS: PaletteAnchors = PaletteAnchors {
    day_rgba: &DAY_RGBA,
    dawn: &DAWN,
    sunset: &SUNSET,
    blue: &BLUE,
    night: &NIGHT,
    fog_strong: |i| matches!(i, 9..=13),
    frost: |i| matches!(i, 9..=12 | 14 | 19 | 22),
    sun_ink: 6,
    cloud_a: 0,
    cloud_b: 9,
    cloud_edge_a: 3,
};

// General river reflection table (reference mode: 32 colors).
const REF_WATER_TABLE: [[u8; 32]; 5] = {
    let bands = [27, 31, 30, 29, 26];
    let mut colors = [[0; 32]; 5];
    let mut i = 0;
    while i < bands.len() {
        colors[i] = [bands[i]; 32];
        colors[i][7] = 28;
        colors[i][8] = 27;
        colors[i][9] = 28;
        colors[i][10] = 27;
        colors[i][11] = 31;
        colors[i][12] = 30;
        colors[i][13] = 29;
        i += 1;
    }
    colors
};

// General river reflection table (weather mode: restricted to 0..26).
const WEATHER_WATER_TABLE: [[u8; 32]; 5] = {
    let bands = [2, 9, 10, 11, 26];
    let mut colors = [[0; 32]; 5];
    let mut i = 0;
    while i < bands.len() {
        colors[i] = [bands[i]; 32];
        colors[i][7] = 3;
        colors[i][8] = 2;
        colors[i][9] = 3;
        colors[i][10] = 2;
        colors[i][11] = 9;
        colors[i][12] = 10;
        colors[i][13] = 11;
        i += 1;
    }
    colors
};

// Per-warehouse reflection LUT (reference mode: 32 colors).
const REF_HOUSE_LUT: [u8; 32] = {
    let mut lut = [29u8; 32];
    lut[7] = 20;
    lut[8] = 7;
    lut[13] = 26;
    lut[14] = 26;
    lut[16] = 25;
    lut[17] = 24;
    lut[18] = 31;
    lut[19] = 27;
    lut[20] = 28;
    lut[21] = 31;
    lut[22] = 29;
    lut[23] = 26;
    lut[24] = 30;
    lut[25] = 25;
    lut
};

// Per-warehouse reflection LUT (weather mode: restricted to 0..26).
const WEATHER_HOUSE_LUT: [u8; 32] = {
    let mut lut = [11u8; 32];
    lut[7] = 20;
    lut[8] = 7;
    lut[13] = 26;
    lut[14] = 26;
    lut[16] = 25;
    lut[17] = 24;
    lut[18] = 9;
    lut[19] = 2;
    lut[20] = 3;
    lut[21] = 9;
    lut[22] = 11;
    lut[23] = 26;
    lut[24] = 10;
    lut[25] = 25;
    lut
};

// (x_start, x_end_inclusive, waterline_y) for each warehouse frontage.
const FRONTAGES: [(usize, usize, usize); 7] = [
    (0, 20, 142),
    (21, 50, 135),
    (51, 74, 129),
    (151, 170, 128),
    (171, 196, 132),
    (197, 230, 138),
    (231, 255, 145),
];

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

// Warm festive lights along Gamle Bybro's railing during Christmas season.
const BRIDGE_LIGHTS: [(usize, usize); 11] = [
    (68, 116),
    (77, 116),
    (86, 116),
    (95, 116),
    (104, 116),
    (113, 116),
    (122, 116),
    (131, 116),
    (140, 116),
    (149, 116),
    (158, 116),
];

fn draw_christmas_tree(pixels: &mut [u8], phase: f64, snowy: bool) {
    // Grand city Christmas tree planted on the foreground quayside (cx=36, base=181, star=115).
    let cx = 36i32;

    // 1. Sturdy trunk and small festive planter base on the quay.
    for y in 175..=182 {
        for x in (cx - 2)..=(cx + 2) {
            dot(pixels, x, y, if x == cx - 2 { 15 } else { 14 });
        }
    }
    for x in (cx - 5)..=(cx + 5) {
        dot(pixels, x, 181, 14);
        dot(pixels, x, 182, 15);
    }

    // 2. Layered, tiered Norway spruce boughs (solid 15 silhouette, 23 foliage, 22 frosty tips).
    // (top_y, height, top_half_w, bot_half_w)
    let tiers: [(i32, i32, i32, i32); 8] = [
        (120, 7, 0, 4),
        (125, 8, 2, 7),
        (131, 9, 4, 10),
        (138, 9, 6, 13),
        (145, 10, 8, 15),
        (153, 10, 10, 17),
        (161, 10, 12, 19),
        (169, 8, 14, 21),
    ];
    for (ti, &(y0, h, w0, w1)) in tiers.iter().enumerate() {
        for dy in 0..h {
            let y = y0 + dy;
            let hw = w0 + (w1 - w0) * dy / (h - 1).max(1);
            for x in (cx - hw)..=(cx + hw) {
                let abs_dx = (x - cx).abs();
                let edge_dist = hw - abs_dx;
                // Gentle scalloped spruce branch tips along the bottom row of each tier.
                if dy == h - 1 && edge_dist > 1 && (abs_dx + ti as i32) % 4 == 2 {
                    continue;
                }
                // Solid painterly foliage layers (no pixel-noise dithering):
                // light/snowy upper crown -> solid spruce body -> deep shadow under each tier.
                let ink = if dy == 0 && edge_dist <= 3 {
                    if snowy { LIGHT } else { 22 }
                } else if dy == 1 && edge_dist <= 1 && snowy {
                    LIGHT
                } else if dy >= h - 2 || edge_dist == 0 {
                    15
                } else if dy <= 2 && x <= cx + 2 {
                    22
                } else {
                    23
                };
                dot(pixels, x, y, ink);
            }
        }
    }

    // 3. Sweeping warm light garlands draped across the boughs.
    let step = (phase / std::f64::consts::TAU * 16.0) as usize % 16;
    let garlands: [(i32, i32, i32); 6] = [
        (129, 5, 2),
        (136, 8, 2),
        (144, 11, 3),
        (152, 13, 3),
        (160, 16, 4),
        (169, 18, 4),
    ];
    for (gi, &(y_mid, hw, sag)) in garlands.iter().enumerate() {
        for dx in -hw..=hw {
            let t = dx as f64 / hw.max(1) as f64;
            // Gentle diagonal swag across the tree.
            let drop = (sag as f64 * (1.0 - t * t) + t * 2.0).round() as i32;
            let x = cx + dx;
            let y = y_mid + drop;
            if (dx + gi as i32 * 2).rem_euclid(3) == 0 {
                let twinkle = ((dx.unsigned_abs() as usize + gi * 3 + step) & 7) == 0;
                dot(pixels, x, y, if twinkle { LIGHT } else { 8 });
                if (dx + gi as i32).rem_euclid(6) == 0 {
                    dot(pixels, x, y + 1, 7);
                }
            } else if (dx + gi as i32 * 2).rem_euclid(3) == 1 {
                dot(pixels, x, y, 7);
            }
        }
    }

    // 4. Red and gold ornaments (2×2 glossy clusters with specular highlight).
    let ornaments: [(i32, i32, u8); 15] = [
        (35, 127, 18),
        (38, 133, 20),
        (32, 135, 18),
        (40, 141, 18),
        (30, 143, 20),
        (36, 146, 18),
        (44, 150, 20),
        (27, 152, 18),
        (34, 155, 20),
        (42, 158, 18),
        (25, 162, 20),
        (33, 164, 18),
        (46, 166, 18),
        (29, 171, 20),
        (41, 172, 20),
    ];
    for (ox, oy, color) in ornaments {
        dot(pixels, ox, oy, 8);
        dot(pixels, ox + 1, oy, color);
        dot(pixels, ox, oy + 1, color);
        dot(pixels, ox + 1, oy + 1, color);
    }

    // 5. Large glowing tree-top star (7×7) crowning the tree at (cx, 116).
    let sy = 116i32;
    // Outer warm halo arms.
    for &(dx, dy) in &[
        (0, -4),
        (0, 4),
        (-4, 0),
        (4, 0),
        (-2, -2),
        (2, -2),
        (-2, 2),
        (2, 2),
    ] {
        dot(pixels, cx + dx, sy + dy, 7);
    }
    // Bright star rays.
    for d in -3..=3 {
        dot(pixels, cx + d, sy, 8);
        dot(pixels, cx, sy + d, 8);
    }
    for &(dx, dy) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        dot(pixels, cx + dx, sy + dy, 8);
    }
    dot(pixels, cx, sy, LIGHT);
}

// Ice skater sprites facing right (mirrored horizontally when gliding left).
// Legend: 'H' hat/hair (14), 'F' face (6), 'S' scarf (8), 'C' coat (custom),
//         'P' pants (15), 'B' skate blade (LIGHT), 'g' ice shadow (13).
const SKATER_SMALL_A: [&str; 8] = [
    "..HH..", "..FF..", "SSCC..", ".CCCC.", "..PP..", ".P..P.", ".B..B.", ".gggg.",
];
const SKATER_SMALL_B: [&str; 8] = [
    "..HH..", "..FF..", ".SCC..", ".CCCC.", "..PP..", "..PP..", "..BB..", ".gggg.",
];

const SKATER_MED_A: [&str; 11] = [
    "...HH...", "...FF...", ".SSCC...", "S.CCCC..", "..CCCC..", "..CCCC..", "...PP...", "..P..P..",
    ".P....P.", ".B....B.", ".gggggg.",
];
const SKATER_MED_B: [&str; 11] = [
    "...HH...", "...FF...", "..SCC...", "..CCCC..", "..CCCC..", "..CCCC..", "...PP...", "...PP...",
    "..P..P..", "..B..B..", "..gggg..",
];

const SKATER_LARGE_A: [&str; 13] = [
    "....HH...",
    "...HFF...",
    ".SSSCCC..",
    "S..CCCC..",
    "...CCCC..",
    "...CCCCC.",
    "...CCCC..",
    "....PPP..",
    "...P..P..",
    "..P....P.",
    ".P.....P.",
    ".BB...BB.",
    ".ggggggg.",
];
const SKATER_LARGE_B: [&str; 13] = [
    "....HH...",
    "...HFF...",
    "..SSCCC..",
    "...CCCC..",
    "...CCCCC.",
    "...CCCC..",
    "...CCCC..",
    "....PP...",
    "...P.P...",
    "...P..P..",
    "..P...P..",
    "..BB.BB..",
    "..ggggg..",
];

fn draw_skater(
    pixels: &mut [u8],
    cx: i32,
    cy: i32,
    facing_right: bool,
    sprite: &[&str],
    coat_ink: u8,
    scarf_ink: u8,
) {
    let h = sprite.len() as i32;
    let w = sprite[0].len() as i32;
    let x0 = cx - w / 2;
    let y0 = cy - h;
    for (row, line) in sprite.iter().enumerate() {
        for (col, ch) in line.bytes().enumerate() {
            let ink = match ch {
                b'H' => 14,
                b'F' => 6,
                b'S' => scarf_ink,
                b'C' => coat_ink,
                b'P' => 15,
                b'B' => LIGHT,
                b'g' => 13,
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

fn draw_frozen_river_details_and_skaters(pixels: &mut [u8], phase: f64) {
    // Crisp frosted ice surface sheen & skate marks across the central open river channel.
    for i in 0..14 {
        let y = 130 + (noise(i + 511) % 52) as i32;
        let x = 77 + (noise(i + 619) % 52) as i32;
        let len = 8 + (noise(i + 727) % 24) as i32;
        let ink = if i % 3 == 0 { 4 } else { 3 };
        for px in x..(x + len).min(150) {
            dot(pixels, px, y, ink);
        }
    }
    // Delicate carved skate arcs on the ice.
    for &(cx, cy, rx, ry) in &[(112i32, 152i32, 18i32, 3i32), (122, 168, 20, 4)] {
        for k in -rx..=rx {
            let t = k as f64 / rx as f64;
            let dy = (ry as f64 * (1.0 - t * t).sqrt()).round() as i32;
            dot(pixels, cx + k, cy + dy, 4);
        }
    }

    // Three skaters gliding in seamless figure-eight loops with depth scaling.
    let stride = (((phase / std::f64::consts::TAU * 16.0) as usize) & 1) == 0;

    // Far skater near Gamle Bybro (slate-blue coat, cream scarf).
    let p1 = phase + 0.4;
    let x1 = 113 + (21.0 * p1.sin()).round_ties_even() as i32;
    let y1 = 143 + (2.0 * (2.0 * p1).sin()).round_ties_even() as i32;
    draw_skater(
        pixels,
        x1,
        y1,
        p1.cos() >= 0.0,
        if stride {
            &SKATER_SMALL_A
        } else {
            &SKATER_SMALL_B
        },
        22,
        6,
    );

    // Mid-channel skater (red winter coat, warm scarf).
    let p2 = phase + 2.5;
    let x2 = 114 + (25.0 * p2.sin()).round_ties_even() as i32;
    let y2 = 158 + (4.0 * (2.0 * p2).sin()).round_ties_even() as i32;
    draw_skater(
        pixels,
        x2,
        y2,
        p2.cos() >= 0.0,
        if !stride {
            &SKATER_MED_A
        } else {
            &SKATER_MED_B
        },
        18,
        8,
    );

    // Foreground skater (ochre coat, crimson scarf) — stays clear of the left quayside.
    let p3 = phase + 4.5;
    let x3 = 123 + (22.0 * p3.sin()).round_ties_even() as i32;
    let y3 = 175 + (4.0 * (2.0 * p3).sin()).round_ties_even() as i32;
    draw_skater(
        pixels,
        x3,
        y3,
        p3.cos() >= 0.0,
        if stride {
            &SKATER_LARGE_A
        } else {
            &SKATER_LARGE_B
        },
        20,
        18,
    );
}

fn draw_bridge_walkers(pixels: &mut [u8], phase: f64, daytime: bool) {
    // Small pedestrian silhouettes strolling across Gamle Bybro (deck y=119, railing y=117, x=75..150).
    let span = 76.0;
    let t = phase / std::f64::consts::TAU;
    let stride = (((t * 24.0) as usize) & 1) == 0;
    let walkers: [(f64, i32, u8); 3] = [
        (0.15, 1, 18),  // crimson coat walking right
        (0.62, -1, 20), // ochre coat walking left
        (0.42, 1, 22),  // blue coat walking right
    ];
    let count = if daytime { 3 } else { 1 };
    for &(offset, dir, coat) in &walkers[..count] {
        let u = (t + offset).rem_euclid(1.0);
        let x = if dir > 0 {
            75 + (u * span).round() as i32
        } else {
            151 - (u * span).round() as i32
        };
        if !(75..=150).contains(&x) {
            continue;
        }
        // Feet stand on the bridge deck (y=118); silhouette rises 6 px above the railing.
        dot(pixels, x, 113, 14); // head
        dot(pixels, x, 114, coat);
        dot(pixels, x + dir, 114, coat);
        dot(pixels, x, 115, coat);
        dot(pixels, x, 116, 15);
        if stride {
            dot(pixels, x - 1, 117, 15);
            dot(pixels, x + 1, 117, 15);
        } else {
            dot(pixels, x, 117, 15);
        }
    }
}

fn draw_chimney_smoke(pixels: &mut [u8], phase: f64, wind: f32) {
    // Gentle woodstove smoke rising from the right warehouse chimney at (203, 51).
    let t = phase / std::f64::consts::TAU;
    let drift = 1.0 + (wind / 6.0).min(2.5);
    for i in 0..6 {
        let age = (t + i as f64 / 6.0).rem_euclid(1.0);
        let rise = (age * 26.0).round() as i32;
        let sway = ((age * 2.0 * std::f64::consts::TAU).sin() * 1.4 + age * 6.0 * f64::from(drift))
            .round() as i32;
        let x = 203 + sway;
        let y = 50 - rise;
        let ink = if age < 0.45 { HAZE } else { CLOUD_EDGE };
        dot(pixels, x, y, ink);
        dot(pixels, x + 1, y, ink);
        if age > 0.25 {
            dot(pixels, x + 1, y - 1, ink);
        }
        if age > 0.55 {
            dot(pixels, x + 2, y - 1, ink);
        }
    }
}

fn draw_sky_birds(pixels: &mut [u8], phase: f64) {
    // Two gentle birds gliding over the river valley with subtle whole-pixel wingbeats.
    let step = (phase / std::f64::consts::TAU * 16.0) as usize % 16;
    let birds: [(i32, i32, f64, usize); 2] = [(134, 60, 0.0, 0), (146, 54, 1.3, 4)];
    for &(bx, by, off, flap_off) in &birds {
        let x = bx + (6.0 * (phase + off).sin()).round_ties_even() as i32;
        let y = by + (2.0 * (phase + off).cos()).round_ties_even() as i32;
        let up = ((step + flap_off) & 3) < 2;
        if up {
            // Classic V-wings raised.
            for &(dx, dy) in &[(-2, -1), (-1, 0), (0, 1), (1, 0), (2, -1)] {
                dot(pixels, x + dx, y + dy, 12);
            }
        } else {
            // Gliding wings level/slightly arched down.
            for &(dx, dy) in &[(-2, 1), (-1, 0), (0, 0), (1, 0), (2, 1)] {
                dot(pixels, x + dx, y + dy, 12);
            }
        }
    }
}

/// Reusable Bryggene frame storage; drawing and RGBA conversion do not allocate.
pub struct Bryggene {
    backdrop: [u8; WIDTH * BACKDROP_HEIGHT],
    pixels: [u8; WIDTH * HEIGHT],
    palette: [[u8; 8]; 32],
    look: Option<WeatherLook>,
    snow: u8,
    sun_elevation: f64,
    hud: Option<Hud>,
    season: Season,
}

impl Default for Bryggene {
    fn default() -> Self {
        let mut frame = Self {
            backdrop: *BACKDROP,
            pixels: [0; WIDTH * HEIGHT],
            palette: DOUBLED_REF_RGBA,
            look: None,
            snow: 0,
            sun_elevation: 4.0,
            hud: None,
            season: Season::Plain,
        };
        frame.draw(0.0);
        frame
    }
}

impl Bryggene {
    pub fn set_season(&mut self, season: Season) {
        self.season = season;
    }

    pub fn set_hud(&mut self, hud: Hud) {
        self.hud = Some(hud);
    }

    pub fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        self.snow = 0;
        self.sun_elevation = sky.sun_elevation;
        self.backdrop.copy_from_slice(BACKDROP_WEATHER);
        let look = apply_sky_and_palette(
            &ANCHORS,
            &BACKDROP_WEATHER[..WIDTH * HORIZON],
            HORIZON,
            7,
            sky,
            conditions,
            &mut self.backdrop[..WIDTH * HORIZON],
            &mut self.palette,
            self.hud.as_ref().map(Hud::sky_gap),
        );
        // During Christmas, keep warehouse windows warmly lit even on short winter days.
        if self.season == Season::Christmas {
            self.palette[7] = [248, 206, 128, 255, 248, 206, 128, 255];
            self.palette[8] = [255, 236, 174, 255, 255, 236, 174, 255];
        }
        self.look = Some(look);
    }

    pub fn panel_theme(&self) -> PanelTheme {
        PanelTheme::from_palette_indices(&self.palette, 0, 5, 10)
    }

    pub fn draw(&mut self, phase: f64) {
        assert!(phase.is_finite());
        let phase = phase.rem_euclid(std::f64::consts::TAU);
        let weather_mode = self.look.is_some();
        let frozen = self
            .look
            .as_ref()
            .is_some_and(|look| look.conditions.frozen);

        // 1. Copy sky + distant town + bridge + upper warehouses (rows 0..HORIZON).
        let (sky, water) = self.pixels.split_at_mut(WIDTH * HORIZON);
        sky.copy_from_slice(&self.backdrop[..WIDTH * HORIZON]);

        // 2. General river reflection (frozen solid without waves when sub-zero).
        let water_table = if weather_mode {
            &WEATHER_WATER_TABLE
        } else {
            &REF_WATER_TABLE
        };
        let reflection_source = if weather_mode {
            &self.backdrop[..WIDTH * HORIZON]
        } else {
            &BACKDROP[..WIDTH * HORIZON]
        };
        for (z, row) in water.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
            let band = match z {
                0..13 => 0,
                13..28 => 1,
                28..44 => 2,
                44..57 => 3,
                _ => 4,
            };
            if frozen {
                let ice_band = match z {
                    0..16 => 4,
                    16..40 => 3,
                    _ => 2,
                };
                if z < 4 {
                    let sample = HORIZON - 1 - z;
                    let source = &reflection_source[sample * WIDTH..(sample + 1) * WIDTH];
                    let table = &water_table[band];
                    for (dst, &src) in row.iter_mut().zip(source) {
                        *dst = table[src as usize];
                    }
                } else {
                    row.fill(ice_band);
                }
                continue;
            }
            let depth = z as f64;
            let shift = ((0.6 + depth / 24.0)
                * ((depth * 1.35 + phase).sin() + 0.5 * (depth * 0.71 - 2.0 * phase).sin()))
            .round_ties_even() as isize;
            let sample = HORIZON
                - 1
                - (depth * 0.82 + (depth / 6.0).min(1.2) * (depth * 1.3 + phase).sin())
                    .round_ties_even() as usize;
            let source = &reflection_source[sample * WIDTH..(sample + 1) * WIDTH];
            let table = &water_table[band];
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

        // 3. Sun/moon glints in the central river channel (suppressed on matte ice).
        let glints = if frozen {
            None
        } else {
            self.look
                .as_ref()
                .map_or(Some((121, false)), |look| look.glints)
        };
        if let Some((x, moon)) = glints {
            let pale = 6;
            let bright = if moon {
                crate::effects::LIGHT
            } else if weather_mode {
                6
            } else {
                8
            };
            for (z, width, offset) in GLINTS {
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

        // 4. Per-warehouse frontage restoration (below HORIZON) and stepped river reflections.
        let house_lut = if weather_mode {
            &WEATHER_HOUSE_LUT
        } else {
            &REF_HOUSE_LUT
        };
        let frontage_source = if weather_mode {
            &self.backdrop[..]
        } else {
            &BACKDROP[..]
        };
        for &(x, end, y) in &FRONTAGES {
            for sy in HORIZON..=y {
                let start = sy * WIDTH;
                self.pixels[start + x..=start + end]
                    .copy_from_slice(&frontage_source[start + x..=start + end]);
            }
            for k in 1..(HEIGHT - y) {
                let kf = k as f64;
                let (dx, sy) = if frozen {
                    (0isize, y - 1 - (k * 94 / 100).min(y - 1))
                } else {
                    (
                        ((0.6 + kf / 20.0)
                            * ((kf * 1.6 + phase).sin() + 0.5 * (kf * 0.48 - 2.0 * phase).sin()))
                        .round_ties_even() as isize,
                        y - 1
                            - (kf * 0.94 + 1.4 * (kf * 1.2 + phase).sin()).round_ties_even()
                                as usize,
                    )
                };
                let left = (x as isize + dx).clamp(0, WIDTH as isize) as usize;
                let right = (end as isize + 1 + dx).clamp(0, WIDTH as isize) as usize;
                let dst_row = (y + k) * WIDTH;
                let src_row = sy * WIDTH;
                for col in left..right {
                    let src_col = (col as isize - dx) as usize;
                    let raw = frontage_source[src_row + src_col] as usize;
                    let reflected = house_lut[raw];
                    // On frozen river ice, keep clean horizontal frost sheen bands over matte reflections.
                    self.pixels[dst_row + col] = if frozen && (k % 5 == 0 || k > 32 && k % 3 == 0) {
                        3
                    } else {
                        reflected
                    };
                }
                if x == 0 && left > 0 {
                    let edge = self.pixels[dst_row + left];
                    self.pixels[dst_row..dst_row + left].fill(edge);
                }
                if end == WIDTH - 1 && right < WIDTH {
                    let edge = self.pixels[dst_row + right - 1];
                    self.pixels[dst_row + right..dst_row + WIDTH].fill(edge);
                }
            }
        }

        // 5. Subtle horizontal river streaks (or frosted ice marks + skaters when frozen).
        if frozen {
            draw_frozen_river_details_and_skaters(&mut self.pixels, phase);
        } else {
            for (dst, &src) in self.pixels[WIDTH * HORIZON..].iter_mut().zip(WATER_STREAKS) {
                if src != 255 {
                    *dst = if weather_mode {
                        match src {
                            27 => 2,
                            29 => 11,
                            30 => 10,
                            other => other,
                        }
                    } else {
                        src
                    };
                }
            }
        }

        // 6. Water weather effects (rain ripples, river wind streaks, fog drift).
        if let Some(look) = &self.look {
            draw_water_weather(&mut self.pixels, HORIZON + 8, 9, look.conditions, phase);
        }

        // 7. Quayside silhouette, bollards, and mooring rope in the foreground.
        for (dst, &src) in self.pixels[WIDTH * HORIZON..].iter_mut().zip(QUAY) {
            if src != 255 {
                *dst = src;
            }
        }

        // 8. Living city details (birds, bridge walkers, chilly chimney smoke) and Christmas decorations.
        if let Some(look) = &self.look {
            let c = look.conditions;
            if self.sun_elevation > -4.0
                && c.precipitation == Precipitation::None
                && !c.fog
                && !c.thunder
            {
                draw_sky_birds(&mut self.pixels, phase);
            }
            if !c.thunder && c.wind < 18.0 {
                draw_bridge_walkers(&mut self.pixels, phase, self.sun_elevation > -6.0);
            }
            if (c.chilly || c.frozen || c.precipitation == Precipitation::Snow) && c.wind < 22.0 {
                draw_chimney_smoke(&mut self.pixels, phase, c.wind);
            }
        }
        if self.season == Season::Christmas {
            for (i, &(x, y)) in BRIDGE_LIGHTS.iter().enumerate() {
                self.pixels[y * WIDTH + x] = if (i & 1) == 0 { 8 } else { 7 };
            }
            draw_christmas_tree(&mut self.pixels, phase, self.snow >= 64);
        }

        // 9. Airborne weather effects and HUD on top.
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

impl Scene for Bryggene {
    fn set_season(&mut self, season: Season) {
        Bryggene::set_season(self, season);
    }

    fn set_hud(&mut self, hud: Hud) {
        Bryggene::set_hud(self, hud);
    }

    fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        Bryggene::set_weather(self, sky, conditions);
    }

    fn set_weather_with_ground(
        &mut self,
        sky: Sky,
        conditions: Conditions,
        ground: crate::GroundState,
    ) {
        self.set_weather(sky, conditions);
        self.snow = ground.coverage();
        crate::effects::tint_snow(&ANCHORS, &mut self.palette, sky, self.snow);
    }

    fn panel_theme(&self) -> PanelTheme {
        Bryggene::panel_theme(self)
    }

    fn draw(&mut self, phase: f64) {
        Bryggene::draw(self, phase);
    }

    fn write_rgba(&self, out: &mut [u8]) {
        Bryggene::write_rgba(self, out);
    }

    fn write_rgba_2x(&self, out: &mut [u8]) {
        Bryggene::write_rgba_2x(self, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::Precipitation;

    #[test]
    fn bryggene_weather_stays_within_32_colors_and_loops() {
        let mut bryggene = Bryggene::default();
        let sky = Sky {
            sun_elevation: 18.0,
            sun_hour_angle: 35.0,
            moon_elevation: -10.0,
            moon_hour_angle: 0.0,
            moon_phase: 0.0,
        };
        for precipitation in [
            Precipitation::None,
            Precipitation::Rain,
            Precipitation::Snow,
        ] {
            bryggene.set_weather(
                sky,
                Conditions {
                    precipitation,
                    cloud: if precipitation == Precipitation::None {
                        0.15
                    } else {
                        0.9
                    },
                    ..Conditions::default()
                },
            );
            bryggene.draw(0.0);
            let start = bryggene.pixels.to_vec();
            assert!(start.iter().all(|&ink| ink < 32));
            bryggene.draw(1.0);
            assert_ne!(bryggene.pixels.as_slice(), start);
            bryggene.draw(std::f64::consts::TAU);
            assert_eq!(bryggene.pixels.as_slice(), start);
        }
    }
}
