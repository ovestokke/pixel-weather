use pixel_weather_scenes::{DISPLAY_BYTES, FRAME_BYTES, MotifKind, Scene, registry};

#[test]
fn free_catalog_matches_legacy_lookup_and_previews() {
    let scenes = registry();
    let ids: Vec<_> = scenes.entries().iter().map(|entry| entry.id).collect();
    assert_eq!(ids, ["fjord", "bryggene", "tjern", "munkegata", "new_york"]);
    assert!(MotifKind::parse("unknown").is_none());
    assert!(scenes.get("unknown").is_none());
    let mut preview = vec![0; FRAME_BYTES];
    let mut native = vec![0; FRAME_BYTES];
    let mut doubled = vec![0; DISPLAY_BYTES];
    for entry in scenes.entries() {
        let kind = MotifKind::parse(entry.id).unwrap();
        assert_eq!(kind.as_str(), entry.id);
        assert!(kind.is_implemented());
        assert!(!entry.name.is_empty());
        let mut legacy = kind.build().unwrap();
        legacy.draw(0.0);
        legacy.write_rgba(&mut native);
        legacy.write_rgba_2x(&mut doubled);
        entry.preview_rgba(&mut preview);
        assert!(native == preview, "{} preview differs", entry.id);
        assert!(preview.chunks_exact(4).all(|pixel| pixel[3] == 255));
    }
}

#[test]
fn all_free_scenes_render_ground_snapshots_without_carrying_preview_state() {
    use pixel_weather_scenes::{
        GroundState,
        weather::{Conditions, Sky},
    };
    let sky = Sky::at(1_784_116_800., 63.43, 10.4);
    for entry in registry().entries() {
        let mut scene = (entry.create)();
        let mut frame = |mm| {
            let mut bytes = vec![0; FRAME_BYTES];
            scene.set_weather_with_ground(sky, Conditions::default(), GroundState::new(0, mm));
            scene.draw(0.5);
            scene.write_rgba(&mut bytes);
            bytes
        };
        let bare = frame(0.);
        let full = frame(5.);
        let partial = frame(2.);
        assert!(
            bare != partial && partial != full,
            "{} has no gradual cover",
            entry.id
        );
        assert!(
            frame(0.) == bare && frame(5.) == full,
            "{} preview leaked",
            entry.id
        );
    }
}

#[test]
fn extra_registrations_are_local_and_cannot_replace_free_scenes() {
    let mut scenes = registry();
    let mut extra = *scenes.get("munkegata").unwrap();
    assert!(extra.location.is_some());
    assert!(scenes.register(extra).is_err());
    extra.id = "";
    assert!(scenes.register(extra).is_err());
    extra.id = "external";
    scenes.register(extra).unwrap();
    assert!(scenes.get("external").is_some());
    assert!(registry().get("external").is_none());
}
