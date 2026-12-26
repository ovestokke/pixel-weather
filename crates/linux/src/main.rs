#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod met;
#[cfg(target_os = "linux")]
mod options;

#[cfg(target_os = "linux")]
fn capabilities_json(registry: &pixel_weather::SceneRegistry) -> serde_json::Value {
    let scenes: Vec<_> = registry.released().map(|scene| scene.id).collect();
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "auto_scene": true,
        "scenes": scenes,
    })
}

#[cfg(target_os = "linux")]
fn resolve_scene<'a>(
    registry: &'a pixel_weather::SceneRegistry,
    motif: &str,
    options: &options::Options,
) -> Option<&'a pixel_weather::SceneDescriptor> {
    if motif == "auto" {
        registry
            .select(options.scene_place())
            .filter(|scene| registry.released().any(|r| r.id == scene.id))
    } else {
        registry.get(motif)
    }
}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    const USAGE: &str = "Usage: pixel-weather SOCKET_PATH MOTIF|auto [--lat LAT --lon LON] [--country CODE] [--region CODE|NAME] [--city NAME] [--status] [--place-label LABEL] [--hud-locale en|nb] [--temp-unit c|k] [--offline | --fixture | --met-user-agent UA]\n       pixel-weather --capabilities";
    let mut args = std::env::args_os().skip(1);
    let (path, motif) = (args.next(), args.next());
    if motif.is_none()
        && path
            .as_deref()
            .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if motif.is_none()
        && path
            .as_deref()
            .is_some_and(|arg| arg == "--version" || arg == "-V")
    {
        println!("pixel-weather {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if motif.is_none() && path.as_deref().is_some_and(|arg| arg == "--capabilities") {
        println!("{}", capabilities_json(&pixel_weather::registry()));
        return ExitCode::SUCCESS;
    }
    let (Some(path), Some(motif)) = (path, motif) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let registry = pixel_weather::registry();
    let Some(motif_str) = motif
        .to_str()
        .filter(|&m| m == "auto" || registry.get(m).is_some())
    else {
        eprintln!("Unknown motif: {}", motif.to_string_lossy());
        return ExitCode::from(2);
    };
    let options = match options::Options::parse(args) {
        Ok(options) => options,
        Err(err) => {
            eprintln!("pixel-weather: {err}");
            return ExitCode::from(2);
        }
    };
    let Some(descriptor) = resolve_scene(&registry, motif_str, &options) else {
        eprintln!("pixel-weather: no released scene available for automatic selection");
        return ExitCode::from(2);
    };
    let scene = (descriptor.create)();
    match linux::serve(std::path::Path::new(&path), descriptor.id, scene, options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("pixel-weather: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("The pixel-stream adapter requires Linux; the renderer is platform-independent.");
    std::process::exit(1);
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use pixel_weather::{SceneDescriptor, SceneGeo, SceneRegistry};
    use std::ffi::OsString;

    fn parse_opts(args: &[&str]) -> options::Options {
        options::Options::parse_with_env(args.iter().map(OsString::from), |_| Ok(None)).unwrap()
    }

    fn unreleased_wip() -> (SceneDescriptor, SceneGeo) {
        (
            SceneDescriptor {
                id: "wip",
                name: "WIP",
                location: Some((63.4305, 10.3951)),
                create: || panic!("unreleased scene must never be instantiated"),
            },
            SceneGeo {
                country: Some("NO"),
                city: Some("Trondheim"),
                radius_km: 100.0,
                priority: 9999,
                global_default: true,
                unreleased: true,
                ..SceneGeo::default()
            },
        )
    }

    #[test]
    fn capabilities_and_auto_exclude_unreleased_scenes() {
        let mut registry = pixel_weather::registry();
        let released: Vec<_> = registry.released().map(|s| s.id).collect();
        let cap = capabilities_json(&registry);
        assert_eq!(cap["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(cap["auto_scene"], true);
        assert_eq!(cap["scenes"], serde_json::json!(released));

        let (desc, geo) = unreleased_wip();
        registry.register_with_geo(desc, geo).unwrap();
        assert_eq!(capabilities_json(&registry)["scenes"], serde_json::json!(released));

        let trondheim = parse_opts(&["--lat", "63.4305", "--lon", "10.3951"]);
        assert_eq!(resolve_scene(&registry, "auto", &trondheim).unwrap().id, "munkegata");

        let mut only_wip = SceneRegistry::default();
        only_wip.register_with_geo(desc, geo).unwrap();
        assert!(resolve_scene(&only_wip, "auto", &trondheim).is_none());
    }

    #[test]
    fn auto_and_manual_scene_selection() {
        let registry = pixel_weather::registry();
        let cases: &[(&[&str], &str)] = &[
            (&[], "tjern"),
            (&["--lat", "63.4305", "--lon", "10.3951"], "munkegata"),
            (&["--lat", "63.13", "--lon", "10.87"], "tjern"),
            (&["--lat", "61.15", "--lon", "6.5"], "fjord"),
            (&["--lat", "40.7450", "--lon", "-73.9870"], "new_york"),
            (&["--lat", "59.9139", "--lon", "10.7522"], "tjern"),
            (&["--lat", "69.6492", "--lon", "18.9553"], "tjern"),
            (&["--lat", "59.9139", "--lon", "10.7522", "--country", "NO"], "fjord"),
            (&["--lat", "64.0149", "--lon", "11.4954", "--country", "NO", "--region", "NO-50"], "munkegata"),
            (&["--city", "Selbu"], "tjern"),
            (&["--lat", "37.5665", "--lon", "126.9780"], "tjern"),
            (&["--lat", "37.5665", "--lon", "126.9780", "--place-label", "Trondheim"], "tjern"),
            (&["--lat", "59.9139", "--lon", "10.7522", "--place-label", "Oslo, NO"], "tjern"),
        ];
        for &(args, expected) in cases {
            let opts = parse_opts(args);
            assert_eq!(resolve_scene(&registry, "auto", &opts).unwrap().id, expected, "{args:?}");
        }

        let trondheim = parse_opts(&["--lat", "63.4305", "--lon", "10.3951"]);
        for id in ["fjord", "bryggene", "tjern", "munkegata", "new_york"] {
            assert_eq!(resolve_scene(&registry, id, &trondheim).unwrap().id, id);
        }
        assert!(resolve_scene(&registry, "unknown", &trondheim).is_none());
    }
}
