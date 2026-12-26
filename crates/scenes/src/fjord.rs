//! Indexed 256×190 Fjord landscape scene.

use crate::effects::{
    PaletteAnchors, WaterSpec, WeatherLook, apply_sky_and_palette, dot, draw_air_weather,
    draw_frozen_surface, draw_glints, draw_water_reflection, draw_water_weather, write_rgba,
    write_rgba_2x,
};
use crate::weather::{Conditions, Precipitation, Sky};
use crate::{HEIGHT, Hud, PanelTheme, Scene, Season, WIDTH, season};

const HORIZON: usize = 118;
const SKYLINE: &[u8; WIDTH * HORIZON] = include_bytes!("../../../assets/fjord/skyline.idx");
const CLEAR_SKYLINE: &[u8; WIDTH * HORIZON] =
    include_bytes!("../../../assets/fjord/skyline-no-sun.idx");
const OVERLAYS: [&[u8; WIDTH * (HEIGHT - HORIZON)]; 2] = [
    include_bytes!("../../../assets/fjord/overlay-0.idx"),
    include_bytes!("../../../assets/fjord/overlay-1.idx"),
];
const PALETTE: &[u8; 27 * 3] = include_bytes!("../../../assets/fjord/palette.rgb");
const RGBA: [[u8; 4]; 27] = {
    let mut colors = [[255; 4]; 27];
    let mut i = 0;
    while i < colors.len() {
        colors[i] = [PALETTE[3 * i], PALETTE[3 * i + 1], PALETTE[3 * i + 2], 255];
        i += 1;
    }
    colors
};
const DOUBLED_RGBA: [[u8; 8]; 32] = {
    let mut colors = [[255; 8]; 32];
    let mut i = 0;
    while i < RGBA.len() {
        let [r, g, b, a] = RGBA[i];
        colors[i] = [r, g, b, a, r, g, b, a];
        i += 1;
    }
    colors
};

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

const ANCHORS: PaletteAnchors = PaletteAnchors {
    day_rgba: &RGBA,
    dawn: &DAWN,
    sunset: &SUNSET,
    blue: &BLUE,
    night: &NIGHT,
    fog_strong: |i| (7..=13).contains(&i),
    frost: |i| matches!(i, 6..=11 | 15..=17),
    sun_ink: 5,
    cloud_a: 0,
    cloud_b: 7,
    cloud_edge_a: 3,
};

// Translate a skyline index into a reflection, or use the underlying water band.
const REFLECTIONS: [[u8; 27]; 5] = {
    let bands = [21, 20, 19, 18, 22];
    let mut colors = [[0; 27]; 5];
    let mut i = 0;
    while i < bands.len() {
        colors[i] = [bands[i]; 27];
        colors[i][9] = 18;
        colors[i][10] = 22;
        colors[i][11] = 23;
        colors[i][12] = 24;
        colors[i][13] = 25;
        colors[i][15] = 22;
        colors[i][16] = 18;
        i += 1;
    }
    colors
};

// (distance from horizon, width, offset from the sun).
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
        0..6 => 0,
        6..16 => 1,
        16..32 => 2,
        32..55 => 3,
        _ => 4,
    },
    reflections: &REFLECTIONS,
    glints: &GLINTS,
    sun_glint_pale: 21,
    sun_glint_bright: 5,
    moon_glint_pale: 19,
    moon_glint_bright: 21,
};

// 20×9 sea kayak + paddler sprites facing right (mirrored when paddling left).
// Legend: 'H' head (14), 'J' bright jacket/PFD (5), 'K' hull (26), 'R' deck rim (6),
//         'D' dark hull shadow/paddle shaft (13), 'P' paddle blade (6), 'w' water ripple (6).
const KAYAK_A: [&str; 9] = [
    "........HH..........",
    ".......HJJ..P.......",
    "........JJ.D........",
    ".......DJJD.........",
    "..RRRR.DKKRRRRR.....",
    ".KKKKKKDKKKKKKKKK...",
    "..DDDDDDDDDDDDDD....",
    "....w.P........ww...",
    ".....ww.............",
];
const KAYAK_B: [&str; 9] = [
    "........HH..........",
    ".......HJJ..........",
    "....P...JJ..........",
    ".....D.DJJD.........",
    "..RRRRDDKKRRRRR.....",
    ".KKKKKKKKKKKKKKKK...",
    "..DDDDDDDDDDDDDD....",
    "...........P...ww...",
    "..........ww........",
];

fn draw_kayak(pixels: &mut [u8], phase: f64) {
    let cx = 152 + (12.0 * phase.sin()).round_ties_even() as i32;
    let cy = 157 + (1.5 * (2.0 * phase).sin()).round_ties_even() as i32;
    let facing_right = phase.cos() >= 0.0;
    let stroke = (((phase / std::f64::consts::TAU * 16.0) as usize) & 1) == 0;
    let sprite = if stroke { &KAYAK_A } else { &KAYAK_B };
    let w = sprite[0].len() as i32;
    let x0 = cx - w / 2;
    let y0 = cy - 6;
    for (row, line) in sprite.iter().enumerate() {
        for (col, ch) in line.bytes().enumerate() {
            let ink = match ch {
                b'H' => 14,
                b'J' => 5,
                b'K' => 26,
                b'R' | b'P' | b'w' => 6,
                b'D' => 13,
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

/// Reusable frame storage; drawing and RGBA conversion do not allocate.
pub struct Fjord {
    skyline: [u8; WIDTH * HORIZON],
    pixels: [u8; WIDTH * HEIGHT],
    palette: [[u8; 8]; 32],
    base_amber: [u8; 8],
    look: Option<WeatherLook>,
    sun_elevation: f64,
    hud: Option<Hud>,
    season: Season,
}

impl Default for Fjord {
    fn default() -> Self {
        let mut frame = Self {
            skyline: *SKYLINE,
            pixels: [0; WIDTH * HEIGHT],
            palette: DOUBLED_RGBA,
            base_amber: DOUBLED_RGBA[season::AMBER as usize],
            look: None,
            sun_elevation: 20.0,
            hud: None,
            season: Season::Plain,
        };
        frame.draw(0.0);
        frame
    }
}

impl Fjord {
    /// Change the optional calendar decorations, not the weather or landscape.
    pub fn set_season(&mut self, season: Season) {
        self.season = season;
    }

    /// Add an optional forecast overlay, independent of the landscape and effects.
    pub fn set_hud(&mut self, hud: Hud) {
        self.hud = Some(hud);
    }

    /// Update the palette and sky from a weather observation and a UTC sky position.
    /// Call `draw` to render with the new state. Without this call, the scene uses
    /// the original reference artwork and palette.
    pub fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        self.sun_elevation = sky.sun_elevation;
        self.look = Some(apply_sky_and_palette(
            &ANCHORS,
            CLEAR_SKYLINE,
            HORIZON,
            5,
            sky,
            conditions,
            &mut self.skyline,
            &mut self.palette,
            self.hud.as_ref().map(Hud::sky_gap),
        ));
        self.base_amber = self.palette[season::AMBER as usize];
    }

    /// Colors for controls beside the picture, from the active artistic palette.
    pub fn panel_theme(&self) -> PanelTheme {
        PanelTheme::from_palette(&self.palette)
    }

    /// Draw at a finite phase in radians, with one full turn per loop.
    pub fn draw(&mut self, phase: f64) {
        assert!(phase.is_finite());
        let phase = phase.rem_euclid(std::f64::consts::TAU);
        let (sky, water) = self.pixels.split_at_mut(WIDTH * HORIZON);
        sky.copy_from_slice(&self.skyline);
        let frozen = self
            .look
            .as_ref()
            .is_some_and(|look| look.conditions.frozen);
        if frozen {
            draw_frozen_surface(water, SKYLINE, &WATER, 21, 20, 19);
        } else {
            draw_water_reflection(water, SKYLINE, &WATER, phase);
            let glints = self
                .look
                .as_ref()
                .map_or(Some((154, false)), |look| look.glints);
            draw_glints(water, &WATER, phase, glints);
        }
        if let Some(look) = &self.look {
            draw_water_weather(&mut self.pixels, HORIZON, 20, look.conditions, phase);
        }
        let boat = if frozen {
            0
        } else {
            (0.48 + 0.48 * phase.sin()).round_ties_even() as usize
        };
        for (dst, &src) in self.pixels[WIDTH * HORIZON..]
            .iter_mut()
            .zip(OVERLAYS[boat])
        {
            if src != 255 {
                *dst = src;
            }
        }
        // Calm-weather kayaker paddling alongside the sailboat (live weather mode only).
        if let Some(look) = &self.look
            && !look.conditions.frozen
            && self.sun_elevation > -4.0
            && look.conditions.precipitation == Precipitation::None
            && !look.conditions.thunder
            && look.conditions.wind < 12.0
        {
            draw_kayak(&mut self.pixels, phase);
        }
        if self.season == Season::Christmas {
            season::decorate_fjord(&mut self.pixels, &mut self.palette, boat);
        } else {
            self.palette[season::AMBER as usize] = self.base_amber;
        }
        if let Some(look) = &self.look {
            draw_air_weather(&mut self.pixels, look.conditions, phase);
        }
        if let Some(hud) = &self.hud {
            hud.draw(&mut self.pixels);
        }
    }

    /// Native 256×190 RGBA8, for previews or other adapters.
    pub fn write_rgba(&self, out: &mut [u8]) {
        write_rgba(&self.pixels, &self.palette, out);
    }

    /// Opaque 512×380 RGBA8. Each source pixel is duplicated in both axes.
    pub fn write_rgba_2x(&self, out: &mut [u8]) {
        write_rgba_2x(&self.pixels, &self.palette, out);
    }
}

impl Scene for Fjord {
    fn set_season(&mut self, season: Season) {
        Fjord::set_season(self, season);
    }

    fn set_hud(&mut self, hud: Hud) {
        Fjord::set_hud(self, hud);
    }

    fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        Fjord::set_weather(self, sky, conditions);
    }

    fn set_weather_with_ground(
        &mut self,
        sky: Sky,
        conditions: Conditions,
        ground: crate::GroundState,
    ) {
        self.set_weather(sky, conditions);
        crate::effects::tint_snow(&ANCHORS, &mut self.palette, sky, ground.coverage());
        self.base_amber = self.palette[season::AMBER as usize];
    }

    fn panel_theme(&self) -> PanelTheme {
        Fjord::panel_theme(self)
    }

    fn draw(&mut self, phase: f64) {
        Fjord::draw(self, phase);
    }

    fn write_rgba(&self, out: &mut [u8]) {
        Fjord::write_rgba(self, out);
    }

    fn write_rgba_2x(&self, out: &mut [u8]) {
        Fjord::write_rgba_2x(self, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DISPLAY_BYTES, DISPLAY_WIDTH, weather};

    fn day() -> Sky {
        Sky {
            sun_elevation: 26.0,
            sun_hour_angle: 12.0,
            moon_elevation: 20.0,
            moon_hour_angle: 24.0,
            moon_phase: 0.41,
        }
    }

    #[test]
    fn celestial_discs_follow_horizon_and_weather() {
        let mut fjord = Fjord::default();
        let mut sky = day();
        let c = Conditions::default();
        fjord.set_weather(sky, c);
        assert!(matches!(
            fjord.look.as_ref().unwrap().glints,
            Some((_, false))
        ));
        for conditions in [
            Conditions { cloud: 0.75, ..c },
            Conditions {
                precipitation: weather::Precipitation::Rain,
                ..c
            },
        ] {
            fjord.set_weather(sky, conditions);
            assert!(fjord.look.as_ref().unwrap().glints.is_none());
            assert!(!fjord.skyline[..WIDTH * 46].contains(&5));
        }
        sky.sun_elevation = -2.0;
        fjord.set_weather(sky, c);
        assert!(fjord.look.as_ref().unwrap().glints.is_none());
        sky.sun_elevation = -17.0;
        fjord.set_weather(sky, c);
        assert!(matches!(
            fjord.look.as_ref().unwrap().glints,
            Some((_, true))
        ));
        sky.moon_elevation = -2.0;
        fjord.set_weather(sky, c);
        assert!(fjord.look.as_ref().unwrap().glints.is_none());
    }

    #[test]
    fn weather_stays_on_the_indexed_grid_and_loops() {
        use weather::Precipitation::*;
        let mut fjord = Fjord::default();
        let mut states = Vec::new();
        for precipitation in [Rain, Sleet, Snow] {
            fjord.set_weather(
                day(),
                Conditions {
                    precipitation,
                    cloud: 0.9,
                    ..Conditions::default()
                },
            );
            fjord.draw(0.0);
            let start = fjord.pixels.to_vec();
            assert!(start.iter().all(|&ink| ink < 32));
            assert!(start.contains(&crate::effects::FALL));
            assert!(!states.contains(&start));
            fjord.draw(1.0);
            assert_ne!(fjord.pixels.as_slice(), start);
            fjord.draw(std::f64::consts::TAU);
            assert_eq!(fjord.pixels.as_slice(), start);
            states.push(start);
        }
    }

    #[test]
    fn christmas_lights_follow_both_positions_of_the_boat() {
        let mut fjord = Fjord::default();
        let mut boat_lights_at_rest = Vec::new();
        for (bob, phase) in [0.0, std::f64::consts::FRAC_PI_2].into_iter().enumerate() {
            fjord.set_season(Season::Plain);
            fjord.draw(phase);
            let before = fjord.pixels;
            assert!(!before.contains(&17));
            fjord.set_season(Season::Christmas);
            fjord.draw(phase);
            let mut tree = 0;
            let mut boat = Vec::new();
            for (i, (&after, &before)) in fjord.pixels.iter().zip(&before).enumerate() {
                if after == before {
                    continue;
                }
                assert_eq!(after, 17);
                let (x, y) = (i % WIDTH, i / WIDTH);
                if (25..=30).contains(&x) && (146..=164).contains(&y) {
                    tree += 1;
                } else {
                    assert!((77..=92).contains(&x) && (121..=146).contains(&(y - bob)));
                    boat.push((x, y - bob));
                }
            }
            assert_eq!(tree, 14);
            assert_eq!(boat.len(), 11);
            if bob == 0 {
                boat_lights_at_rest = boat;
            } else {
                assert_eq!(boat, boat_lights_at_rest);
            }
        }
        let original_amber = DOUBLED_RGBA[season::AMBER as usize];
        fjord.set_season(Season::Plain);
        fjord.draw(0.0);
        assert_eq!(fjord.palette[season::AMBER as usize], original_amber);
    }

    #[test]
    fn forecast_hud_stays_in_the_sky() {
        let mut fjord = Fjord::default();
        fjord.set_weather(day(), Conditions::default());
        fjord.draw(1.0);
        let before = fjord.pixels;
        fjord.set_hud(Hud::new("Tromsø", Some((-4.0, 6.2, Some(278.0)))));
        fjord.draw(1.0);
        assert_ne!(fjord.pixels[..42 * WIDTH], before[..42 * WIDTH]);
        assert_eq!(fjord.pixels[42 * WIDTH..], before[42 * WIDTH..]);
        assert!(fjord.pixels.iter().all(|&ink| ink < 32));
    }

    #[test]
    fn native_and_doubled_match_at_every_pixel() {
        let mut fjord = Fjord::default();
        fjord.draw(std::f64::consts::FRAC_PI_2);
        let mut native = vec![0; WIDTH * HEIGHT * 4];
        let mut scaled = vec![0; DISPLAY_BYTES];
        fjord.write_rgba(&mut native);
        fjord.write_rgba_2x(&mut scaled);
        for (i, dst) in scaled.as_chunks::<4>().0.iter().enumerate() {
            let j = (i / DISPLAY_WIDTH / 2 * WIDTH + i % DISPLAY_WIDTH / 2) * 4;
            assert_eq!(dst, &native[j..j + 4]);
        }
    }
}
