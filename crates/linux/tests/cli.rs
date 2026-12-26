#![cfg(target_os = "linux")]

use std::fs;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_pixel-weather");

#[test]
fn capabilities_probe_is_offline_and_side_effect_free() {
    let cache = std::env::temp_dir().join(format!("pixel-weather-cap-{}", std::process::id()));
    let _ = fs::remove_dir_all(&cache);
    fs::create_dir_all(&cache).unwrap();

    let output = Command::new(BIN)
        .arg("--capabilities")
        .env("XDG_CACHE_HOME", &cache)
        .env("PIXEL_WEATHER_MET_USER_AGENT", "invalid")
        .env("PIXEL_WEATHER_LAT", "not-a-number")
        .env("PIXEL_WEATHER_LON", "999")
        .output()
        .unwrap();
    let cache_empty = fs::read_dir(&cache).unwrap().next().is_none();
    let _ = fs::remove_dir_all(&cache);

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert!(cache_empty, "--capabilities must not create cache files");

    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let expected: Vec<_> = pixel_weather::registry().released().map(|s| s.id).collect();
    assert_eq!(parsed["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(parsed["auto_scene"], true);
    assert_eq!(parsed["scenes"], serde_json::json!(expected));
}

#[test]
fn help_version_and_unknown_motif_remain_backwards_compatible() {
    let version = Command::new(BIN).arg("--version").output().unwrap();
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8(version.stdout).unwrap().trim(),
        format!("pixel-weather {}", env!("CARGO_PKG_VERSION"))
    );

    let help = Command::new(BIN).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8(help.stdout).unwrap().contains("--capabilities"));

    assert_eq!(Command::new(BIN).output().unwrap().status.code(), Some(2));

    let unknown = Command::new(BIN)
        .args(["/tmp/unused-pixel-weather.sock", "bogus"])
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(unknown.stderr).unwrap().trim(),
        "Unknown motif: bogus"
    );
}
