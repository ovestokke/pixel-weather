//! Companion UI colors derived from the same indexed palette as the scene.

pub type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PanelTheme {
    pub surface: Rgb,
    pub raised: Rgb,
    pub foreground: Rgb,
    pub muted: Rgb,
    pub temperature: Rgb,
    pub precipitation: Rgb,
    pub selection: Rgb,
    pub divider: Rgb,
}

fn mix(a: Rgb, b: Rgb, amount: u16) -> Rgb {
    std::array::from_fn(|i| {
        ((u16::from(a[i]) * (100 - amount) + u16::from(b[i]) * amount + 50) / 100) as u8
    })
}

fn luminance(rgb: Rgb) -> f64 {
    let linear = rgb.map(|channel| {
        let v = f64::from(channel) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
}

fn brighten(mut ink: Rgb, background: Rgb, ratio: f64) -> Rgb {
    let target = ratio * (luminance(background) + 0.05) - 0.05;
    while luminance(ink) < target && ink != [255; 3] {
        ink = ink.map(|v| v.saturating_add((255 - v).div_ceil(7)));
    }
    ink
}

impl PanelTheme {
    pub(crate) fn from_palette(palette: &[[u8; 8]; 32]) -> Self {
        Self::from_palette_indices(palette, 0, 4, 19)
    }

    pub(crate) fn from_palette_indices(
        palette: &[[u8; 8]; 32],
        sky_idx: usize,
        horizon_idx: usize,
        water_idx: usize,
    ) -> Self {
        let color = |i: usize| {
            let [r, g, b, ..] = palette[i];
            [r, g, b]
        };
        let sky = color(sky_idx);
        let horizon = color(horizon_idx);
        let water = color(water_idx);
        let warm = horizon[0].saturating_sub(horizon[2]) >= 14
            && horizon[0].saturating_sub(horizon[1]) >= 10;
        let ambient = if warm {
            mix(sky, horizon, 86)
        } else {
            mix(sky, water, 42)
        };
        let surface = mix([10, 15, 24], ambient, if warm { 30 } else { 34 });
        let raised = mix(surface, ambient, 15);
        Self {
            surface,
            raised,
            foreground: brighten(mix([245, 247, 244], horizon, 15), raised, 4.5),
            muted: brighten(mix([190, 195, 205], horizon, 22), raised, 4.5),
            temperature: brighten(mix([248, 174, 119], horizon, 23), raised, 3.0),
            precipitation: brighten(mix([111, 205, 235], water, 19), raised, 3.0),
            selection: brighten(mix([246, 231, 183], horizon, 29), raised, 3.0),
            divider: mix(surface, ambient, 30),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Fjord,
        weather::{Conditions, Sky},
    };

    #[test]
    fn panels_follow_the_sky_with_readable_labels_and_distinct_bars() {
        let mut fjord = Fjord::default();
        let mut sky = Sky {
            sun_elevation: 2.0,
            sun_hour_angle: 55.0,
            moon_elevation: -10.0,
            moon_hour_angle: 0.0,
            moon_phase: 0.0,
        };
        fjord.set_weather(sky, Conditions::default());
        let sunset = fjord.panel_theme();
        sky.sun_elevation = -19.0;
        fjord.set_weather(sky, Conditions::default());
        let night = fjord.panel_theme();
        assert!(sunset.surface[0] > sunset.surface[2]);
        assert!(night.surface[2] > night.surface[0]);
        assert_ne!(sunset.surface, night.surface);
        sky.sun_elevation = 26.0;
        let rain = Conditions {
            cloud: 0.96,
            precipitation: crate::weather::Precipitation::Rain,
            ..Conditions::default()
        };
        fjord.set_weather(sky, rain);
        let overcast = fjord.panel_theme();
        assert_ne!(overcast.surface, night.surface);
        for theme in [sunset, night, overcast] {
            let bg = luminance(theme.raised) + 0.05;
            for ink in [theme.foreground, theme.muted] {
                assert!((luminance(ink) + 0.05) / bg >= 4.5);
            }
            for ink in [theme.temperature, theme.precipitation, theme.selection] {
                assert!((luminance(ink) + 0.05) / bg >= 3.0);
            }
            assert!(theme.temperature[0] > theme.temperature[2]);
            assert!(theme.precipitation[2] > theme.precipitation[0]);
        }
    }
}
