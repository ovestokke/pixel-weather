//! Platform-independent 256×190 indexed fjord renderer.

mod fjord_weather;
mod hud;
mod panel_theme;
mod season;
pub mod weather;

pub use hud::{Hud, HudLocale};
pub use panel_theme::{PanelTheme, Rgb};
pub use season::Season;

use fjord_weather::Look;
use weather::{Conditions, Sky};

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 190;
pub const DISPLAY_WIDTH: usize = 2 * WIDTH;
pub const DISPLAY_HEIGHT: usize = 2 * HEIGHT;
pub const DISPLAY_BYTES: usize = DISPLAY_WIDTH * DISPLAY_HEIGHT * 4;
pub const LOOP_SECONDS: f64 = 9.6;

const HORIZON: usize = 118;
const SKYLINE: &[u8; WIDTH * HORIZON] = include_bytes!("../assets/fjord/skyline.idx");
const OVERLAYS: [&[u8; WIDTH * (HEIGHT - HORIZON)]; 2] = [
    include_bytes!("../assets/fjord/overlay-0.idx"),
    include_bytes!("../assets/fjord/overlay-1.idx"),
];
const PALETTE: &[u8; 27 * 3] = include_bytes!("../assets/fjord/palette.rgb");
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

/// Reusable frame storage; drawing and RGBA conversion do not allocate.
pub struct Fjord {
    skyline: [u8; WIDTH * HORIZON],
    pixels: [u8; WIDTH * HEIGHT],
    palette: [[u8; 8]; 32],
    base_amber: [u8; 8],
    look: Option<Look>,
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
        self.look = Some(Look::new(
            sky,
            conditions,
            &mut self.skyline,
            &mut self.palette,
            self.hud.as_ref().map(|hud| hud.sky_gap),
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
        for (z, row) in water.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
            let band = match z {
                0..6 => 0,
                6..16 => 1,
                16..32 => 2,
                32..55 => 3,
                _ => 4,
            };
            let depth = z as f64;
            let shift = ((0.6 + depth / 24.0)
                * ((depth * 1.35 + phase).sin() + 0.5 * (depth * 0.71 - 2.0 * phase).sin()))
            .round_ties_even() as isize;
            let sample = HORIZON
                - 1
                - (depth * 0.82 + (depth / 6.0).min(1.2) * (depth * 1.3 + phase).sin())
                    .round_ties_even() as usize;
            let source = &SKYLINE[sample * WIDTH..(sample + 1) * WIDTH];
            let table = &REFLECTIONS[band];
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
        let glints = self
            .look
            .as_ref()
            .map_or(Some((154, false)), |look| look.glints);
        if let Some((x, moon)) = glints {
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
                water[start - 2..start + width + 2].fill(if moon { 19 } else { 21 });
                if z < 40 || wave > 0.0 {
                    water[start..start + width].fill(if moon { 21 } else { 5 });
                }
            }
        }
        if let Some(look) = &self.look {
            look.water_effects(phase, &mut self.pixels);
        }
        let boat = (0.48 + 0.48 * phase.sin()).round_ties_even() as usize;
        for (dst, &src) in self.pixels[WIDTH * HORIZON..]
            .iter_mut()
            .zip(OVERLAYS[boat])
        {
            if src != 255 {
                *dst = src;
            }
        }
        if self.season == Season::Christmas {
            season::decorate_fjord(&mut self.pixels, &mut self.palette, boat);
        } else {
            self.palette[season::AMBER as usize] = self.base_amber;
        }
        if let Some(look) = &self.look {
            look.air_effects(phase, &mut self.pixels);
        }
        if let Some(hud) = &self.hud {
            hud.draw(&mut self.pixels);
        }
    }

    /// Native 256×190 RGBA8, for previews or other adapters.
    pub fn write_rgba(&self, out: &mut [u8]) {
        assert_eq!(out.len(), WIDTH * HEIGHT * 4);
        for (dst, &ink) in out.as_chunks_mut::<4>().0.iter_mut().zip(&self.pixels) {
            let [r, g, b, a, ..] = self.palette[ink as usize];
            *dst = [r, g, b, a];
        }
    }

    /// Opaque 512×380 RGBA8. Each source pixel is duplicated in both axes.
    pub fn write_rgba_2x(&self, out: &mut [u8]) {
        assert_eq!(out.len(), DISPLAY_BYTES);
        let source = self.pixels.as_chunks::<WIDTH>().0;
        for (rows, src) in out
            .as_chunks_mut::<{ DISPLAY_WIDTH * 8 }>()
            .0
            .iter_mut()
            .zip(source)
        {
            let (top, bottom) = rows.split_at_mut(DISPLAY_WIDTH * 4);
            for (dst, &ink) in top.as_chunks_mut::<8>().0.iter_mut().zip(src) {
                *dst = self.palette[ink as usize];
            }
            bottom.copy_from_slice(top);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            assert!(start.contains(&fjord_weather::FALL));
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
