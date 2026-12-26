use pixel_weather_scenes::{
    Fjord, Rgb,
    weather::{Conditions, Precipitation, Sky},
};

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
        precipitation: Precipitation::Rain,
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
