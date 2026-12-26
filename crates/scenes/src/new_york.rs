//! Manhattan at street level. The skyline, roadway and near block have separate
//! depth and lighting rules. Only the weather-independent reference uses 32 inks.
use std::f64::consts::TAU;

use crate::effects::{
    HAZE, LIGHT, PaletteAnchors, apply_sky_and_palette, blend, dot, draw_air_weather, noise, rgb,
    run, write_rgba, write_rgba_2x,
};
use crate::street::{Puddles, Walkers, settled};
use crate::weather::{Conditions, Precipitation, Sky};
use crate::{GroundState, HEIGHT, Hud, PanelTheme, Scene, Season, WIDTH};

type Canvas = [u8; WIDTH * HEIGHT];
const SKYLINE: &[u8; WIDTH * 133] = include_bytes!("../../../assets/new_york/skyline.idx");
const CLOUDS: &[u8; WIDTH * 30] = include_bytes!("../../../assets/new_york/clouds.idx");
const ROAD: &[u8; WIDTH * (HEIGHT - 133)] = include_bytes!("../../../assets/new_york/road.idx");
const BLOCK: &[u8; WIDTH * 133] = include_bytes!("../../../assets/new_york/block.idx");
const PALETTE: &[u8; 96] = include_bytes!("../../../assets/new_york/palette.rgb");

// Reserve the HUD outline and weather inks in live mode. The two paving
// shades must be independent of the sky so rain can darken the street.
const LIVE: [u8; 32] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 20, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 13,
    26, 12, 7, 25, 11, 4,
];
const DAY: [[u8; 4]; 27] = {
    let mut colors = [[255; 4]; 27];
    let mut i = 0;
    while i < 27 {
        let j = match i {
            14 => 6,
            25 => 29,
            _ => i,
        } * 3;
        colors[i] = [PALETTE[j], PALETTE[j + 1], PALETTE[j + 2], 255];
        i += 1;
    }
    colors
};
const ANCHORS: PaletteAnchors = PaletteAnchors {
    day_rgba: &DAY,
    dawn: &[
        0x675d91, 0x837ca7, 0xb2a0bc, 0xe3adb1, 0xffc5a2, 0xffe3b5, 0x252339, 0x373149, 0x504761,
        0x706079, 0x9a8393, 0xb99b9c, 0x925a5c, 0xcc886a, 0x211d31, 0xffd993, 0xfff3cf, 0x6f3944,
        0x9b4847, 0xbc614c, 0xf8a565, 0x344044, 0x53645b, 0x787952, 0xb4a265, 0x846c7b, 0xefa337,
    ],
    sunset: &[
        0x534c84, 0x836399, 0xbe7e96, 0xf29a86, 0xffb77e, 0xffde96, 0x211e37, 0x382b48, 0x523d5b,
        0x70526e, 0x966e84, 0xc88a87, 0x944b4b, 0xda7851, 0x1d1c30, 0xffd682, 0xffedb1, 0x703142,
        0xa3403e, 0xd56043, 0xff9954, 0x2c3240, 0x454b48, 0x6e6a48, 0xac8c50, 0x826074, 0xf79722,
    ],
    blue: &[
        0x242851, 0x344379, 0x5e6493, 0x8f81a4, 0xc39099, 0xf1b58d, 0x12132b, 0x1c2039, 0x303454,
        0x444569, 0x625e80, 0x837690, 0x553947, 0x8c5553, 0x12122c, 0xffc269, 0xffefb4, 0x462338,
        0x6e373f, 0x9c493d, 0xee8942, 0x142637, 0x25404b, 0x3b5455, 0x6c755d, 0x484861, 0xd78022,
    ],
    night: &[
        0x0b1230, 0x15214a, 0x21365e, 0x354a78, 0x52648d, 0x817ba1, 0x090f21, 0x111831, 0x1a2646,
        0x2a385c, 0x3e5076, 0x526488, 0x39243b, 0x744047, 0x080e20, 0xffb858, 0xffe8a5, 0x291831,
        0x50243b, 0x773542, 0xe67732, 0x0e1b30, 0x183246, 0x25455a, 0x42625e, 0x233153, 0xc47625,
    ],
    fog_strong: |i| matches!(i,0..=5 | 9..=11),
    frost: |i| matches!(i, 21..=24),
    sun_ink: 16,
    cloud_a: 0,
    cloud_b: 2,
    cloud_edge_a: 3,
};

const PUDDLES: Puddles = Puddles {
    mask: include_bytes!("../../../assets/new_york/pools.idx"),
    // Compress the tall tower into the long central pool. The two curbside
    // puddles see the nearest windows and lamps, not the distant skyline.
    reflected_row: |x, y| match x {
        113..=151 => 131usize.saturating_sub(y.saturating_sub(146) * 5 / 2),
        0..=64 | 200.. => 139 - y.saturating_sub(163) * 2,
        _ => 139 - (y - 140) * 2,
    },
    reflect: |ink| match ink {
        0..=5 | 11 => 10,
        6 | 7 | 14 | 21 => 7,
        8 | 9 | 22..=24 => 8,
        12 | 13 | 17..=19 => 12,
        15 | 16 | LIGHT => 15,
        20 | 26 => 20,
        _ => 9,
    },
    lamp: |x| if x < 128 { (43, 174) } else { (221, 179) },
    gold: [20, 15],
};
const WALKERS: Walkers = Walkers {
    coats: [(19, 17), (22, 21), (26, 13)],
    skin: 15,
    shadow: 8,
    paths: |dir, progress| {
        if dir > 0 {
            159 + progress / 80
        } else {
            168 - progress / 96
        }
    },
};

fn doubled([r, g, b]: [u8; 3]) -> [u8; 8] {
    [r, g, b, 255, r, g, b, 255]
}

pub struct NewYork {
    backdrop: Canvas,
    pixels: Canvas,
    palette: [[u8; 8]; 32],
    conditions: Option<Conditions>,
    hud: Option<Hud>,
    season: Season,
    lit: bool,
    snow: u8,
}

impl Default for NewYork {
    fn default() -> Self {
        let mut scene = Self {
            backdrop: [0; WIDTH * HEIGHT],
            pixels: [0; WIDTH * HEIGHT],
            palette: std::array::from_fn(|i| {
                doubled([PALETTE[3 * i], PALETTE[3 * i + 1], PALETTE[3 * i + 2]])
            }),
            conditions: None,
            hud: None,
            season: Season::Plain,
            lit: false,
            snow: 0,
        };
        scene.backdrop[..SKYLINE.len()].copy_from_slice(SKYLINE);
        scene.compose(true);
        scene.draw(0.0);
        scene
    }
}

fn wet(c: Conditions) -> bool {
    matches!(c.precipitation, Precipitation::Rain | Precipitation::Sleet)
}

impl NewYork {
    fn compose(&mut self, clouds: bool) {
        let live = self.conditions.is_some();
        let c = self.conditions.unwrap_or_default();
        let p = &mut self.backdrop;
        let snow = if self.lit { 11 } else { LIGHT };
        for (i, &src) in SKYLINE.iter().enumerate() {
            let x = i % WIDTH;
            let y = i / WIDTH;
            if src < 6 {
                if clouds && (38..68).contains(&y) && p[i] < 6 {
                    let cloud = CLOUDS[i - 38 * WIDTH];
                    if cloud != 255 {
                        p[i] = cloud;
                    }
                }
                continue;
            }
            if !live {
                continue;
            }
            let tower = (125..=143).contains(&x) && y < 111;
            p[i] = if c.fog {
                if tower || src == 8 { 10 } else { HAZE }
            } else if self.lit && tower && y < 65 && matches!(src, 13 | 15 | 16) {
                if y < 54 { 16 } else { 15 }
            } else if self.lit && (src == 14 || src == 15 && !tower) {
                20
            } else if tower && y > 64 && self.lit && src == 15 {
                10
            } else {
                LIVE[src as usize]
            };
        }
        for (i, &src) in ROAD.iter().enumerate() {
            let x = i % WIDTH;
            let y = 133 + i / WIDTH;
            let ink = if !live {
                src
            } else if settled(x, y, self.snow) {
                match src {
                    6..=8 => 9,
                    9 | 10 => HAZE,
                    _ => snow,
                }
            } else if src == 31 {
                11
            } else {
                LIVE[src as usize]
            };
            p[SKYLINE.len() + i] = ink;
        }
        let mut roof_seen = [false; WIDTH];
        for (i, &src) in BLOCK.iter().enumerate() {
            if src == 255 {
                continue;
            }
            let x = i % WIDTH;
            let y = 40 + i / WIDTH;
            let dst = i + 40 * WIDTH;
            let mut ink = if live { LIVE[src as usize] } else { src };
            if c.fog && (92..=165).contains(&x) && y < 135 {
                ink = if src < 9 { 9 } else { 10 };
            } else if self.lit {
                // Window panes are bounded by the original dark muntins. Keep
                // the iron fire escapes and leaf silhouettes in front of them.
                if matches!(src, 8 | 9)
                    && !(77..=181).contains(&x)
                    && y < 122
                    && noise(x / 7 + y / 11 * 43).is_multiple_of(4)
                {
                    ink = if y % 5 == 0 { 15 } else { 20 };
                } else if matches!(src, 13 | 25) && y > 124 && !(88..=189).contains(&x) {
                    ink = 20;
                } else if src == 14 && y > 100 {
                    ink = 15;
                }
            }
            if self.snow > 0 && settled(x, y, self.snow) {
                let ledge = !roof_seen[x] && y < 109
                    || src == 24 && y > 100
                    || src == 26 && y == 135
                    || src == 4 && y > 112;
                if ledge {
                    ink = snow;
                }
            }
            roof_seen[x] = true;
            p[dst] = ink;
        }
        if self.lit {
            for (x, y) in [(43, 117), (221, 123)] {
                run(p, x - 2, y, 5, 15);
                for dy in -2..=2 {
                    run(p, x - 1, y + dy, 3, 16);
                }
                dot(p, x - 3, y, 20);
                dot(p, x + 3, y, 20);
            }
        }
    }
}

impl Scene for NewYork {
    fn set_season(&mut self, season: Season) {
        self.season = season;
    }
    fn set_hud(&mut self, hud: Hud) {
        self.hud = Some(hud);
    }
    fn set_weather(&mut self, sky: Sky, conditions: Conditions) {
        self.set_weather_with_ground(sky, conditions, GroundState::default());
    }
    fn set_weather_with_ground(&mut self, sky: Sky, conditions: Conditions, ground: GroundState) {
        let look = apply_sky_and_palette(
            &ANCHORS,
            SKYLINE,
            133,
            6,
            sky,
            conditions,
            &mut self.backdrop[..SKYLINE.len()],
            &mut self.palette,
            self.hud.as_ref().map(Hud::sky_gap),
        );
        let c = look.conditions;
        self.conditions = Some(c);
        self.snow = ground.coverage();
        self.lit = sky.sun_elevation < 3. || wet(c) || c.fog;
        if self.lit {
            self.palette[15] = doubled(rgb(0xffc269));
            self.palette[16] = doubled(rgb(0xffebbd));
            self.palette[20] = doubled(rgb(0xe78840));
        }
        if wet(c) {
            let daylight = ((sky.sun_elevation + 8.) / 18.).clamp(0., 1.);
            self.palette[25] = doubled(blend(rgb(0x162444), rgb(0x54617a), daylight));
            self.palette[11] = doubled(blend(rgb(0x384e72), rgb(0x8598af), daylight));
        }
        self.compose(sky.sun_elevation >= 0. && !wet(c) && !c.fog && c.cloud < 0.7);
    }
    fn panel_theme(&self) -> PanelTheme {
        PanelTheme::from_palette_indices(&self.palette, 0, 4, 25)
    }
    fn draw(&mut self, phase: f64) {
        assert!(phase.is_finite());
        let phase = phase.rem_euclid(TAU);
        let tick = (phase / TAU * 192.) as usize;
        let p = &mut self.pixels;
        p.copy_from_slice(&self.backdrop);
        if self.season == Season::Christmas {
            for (x, y) in [(51, 119), (217, 120), (85, 120), (182, 120)] {
                for (i, (dx, dy)) in [
                    (-4, -2),
                    (-2, -1),
                    (1, 0),
                    (4, -1),
                    (-4, 2),
                    (-1, 3),
                    (2, 4),
                    (5, 3),
                ]
                .into_iter()
                .enumerate()
                {
                    dot(p, x + dx, y + dy, if i % 3 == 0 { 20 } else { 16 });
                }
            }
        }
        let Some(c) = self.conditions else {
            if let Some(hud) = &self.hud {
                hud.draw(p);
            }
            return;
        };
        if wet(c) || c.frozen {
            PUDDLES.draw(p, c, tick);
            if self.snow > 0 {
                for (i, &pool) in PUDDLES.mask.iter().enumerate() {
                    if pool != 0 && settled(i % WIDTH, 140 + i / WIDTH, self.snow) {
                        p[140 * WIDTH + i] = self.backdrop[140 * WIDTH + i];
                    }
                }
            }
        }
        if !wet(c) && c.wind < 14. && (self.lit || c.chilly || c.frozen) {
            steam(p, tick, c.wind);
        }
        if !self.lit
            && !c.frozen
            && c.precipitation == Precipitation::None
            && c.wind < 12.
            && !c.thunder
        {
            WALKERS.draw(p, tick);
        }
        draw_air_weather(p, c, phase);
        if let Some(hud) = &self.hud {
            hud.draw(p);
        }
    }
    fn write_rgba(&self, out: &mut [u8]) {
        write_rgba(&self.pixels, &self.palette, out);
    }
    fn write_rgba_2x(&self, out: &mut [u8]) {
        write_rgba_2x(&self.pixels, &self.palette, out);
    }
}

// A little steam rises from the manhole in the left foreground. Stagger the
// plumes so the source stays put and individual pixels curl into the breeze.
fn steam(p: &mut Canvas, tick: usize, wind: f32) {
    for (i, delay) in [0, 7, 14, 21, 28, 35, 42].into_iter().enumerate() {
        let age = ((tick + delay) % 48) as i32;
        let x = 93
            + (i as i32 % 3) * 3
            + age * (wind as i32 + 3) / 40
            + [0, 1, 2, 1, 0, -1, 0, 1][age as usize / 8];
        let y = 176 - age / 2;
        let w = 1 + (32 - (age - 32).abs()) / 8;
        run(p, x - w / 2, y, w, if age < 34 { HAZE } else { 10 });
        if w > 3 {
            run(p, x - 1, y - 1, 3, 11);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::Precipitation;

    fn sky(elevation: f64) -> Sky {
        Sky {
            sun_elevation: elevation,
            sun_hour_angle: 22.0,
            moon_elevation: 18.0,
            moon_hour_angle: 20.0,
            moon_phase: 0.3,
        }
    }

    #[test]
    fn weather_is_indexed_animated_and_seamless() {
        let mut scene = NewYork::default();
        for c in [
            Conditions::default(),
            Conditions {
                precipitation: Precipitation::Rain,
                intensity: 0.8,
                ..Default::default()
            },
            Conditions {
                precipitation: Precipitation::Snow,
                intensity: 0.7,
                ..Default::default()
            },
            Conditions {
                frozen: true,
                ..Default::default()
            },
            Conditions {
                fog: true,
                ..Default::default()
            },
        ] {
            scene.set_weather(sky(18.0), c);
            scene.draw(0.0);
            let first = scene.pixels;
            assert!(first.iter().all(|&ink| ink < 32));
            scene.draw(1.2);
            assert!(scene.pixels != first);
            scene.draw(TAU);
            assert!(scene.pixels == first);
        }
    }

    #[test]
    fn rain_only_alters_puddles_and_winter_ice_stays_still() {
        let mut scene = NewYork::default();
        let rain = Conditions {
            precipitation: Precipitation::Rain,
            intensity: 0.9,
            ..Default::default()
        };
        scene.set_weather(sky(-16.0), rain);
        let mut first = [0; WIDTH * HEIGHT];
        let mut later = first;
        scene.draw(0.0);
        first.copy_from_slice(&scene.pixels);
        scene.draw(1.1);
        later.copy_from_slice(&scene.pixels);
        assert!(first != later);
        let mut dry = scene.backdrop;
        PUDDLES.draw(&mut dry, rain, 12);
        assert!(dry[140 * WIDTH..] != scene.backdrop[140 * WIDTH..]);
        for (i, &mask) in PUDDLES.mask.iter().enumerate() {
            if mask == 0 {
                assert_eq!(dry[140 * WIDTH + i], scene.backdrop[140 * WIDTH + i]);
            }
        }
        let ice = Conditions {
            frozen: true,
            ..Default::default()
        };
        let mut frosted = scene.backdrop;
        PUDDLES.draw(&mut frosted, ice, 0);
        let first = frosted;
        PUDDLES.draw(&mut frosted, ice, 12);
        assert!(first[140 * WIDTH..] == frosted[140 * WIDTH..]);
        assert!(first[140 * WIDTH..] != scene.backdrop[140 * WIDTH..]);
    }

    #[test]
    fn cold_clear_keeps_snow_and_season_is_reversible() {
        use crate::GroundState;
        let mut scene = NewYork::default();
        let clear = Conditions {
            chilly: true,
            ..Default::default()
        };
        let snow = Conditions {
            precipitation: Precipitation::Snow,
            ..clear
        };
        scene.set_weather(sky(18.0), clear);
        let bare = scene.backdrop;
        let ground = GroundState::new(0, 4.5);
        scene.set_weather_with_ground(sky(18.0), snow, ground);
        scene.set_weather_with_ground(sky(18.0), clear, ground);
        let settled = scene.backdrop;
        assert!(bare != settled);
        assert!((141..190).any(|y| (0..WIDTH).any(|x| {
            let i = y * WIDTH + x;
            bare[i] != settled[i] && (9..=11).any(|ink| settled[i] == ink)
        })));
        scene.set_weather_with_ground(sky(18.0), clear, GroundState::default());
        assert!(scene.backdrop == bare);
        scene.set_weather_with_ground(sky(18.0), clear, ground);
        scene.draw(0.0);
        let plain = scene.pixels;
        scene.set_season(Season::Christmas);
        scene.draw(0.0);
        assert!(scene.pixels != plain);
        scene.set_season(Season::Plain);
        scene.draw(0.0);
        assert!(scene.pixels == plain);
    }
}
