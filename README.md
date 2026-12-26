# Pixel Weather

Rust pixel-art weather engine for [Noctalia](https://noctalia.dev/) on Linux (`x86_64` and `aarch64`).

It renders five 256×190 pixel-art scenes scaled 2× (512×380) with astronomical lighting and optional [MET Norway](https://www.met.no/) forecasts: Fjord (sailboat and kayaker), Bryggene (Trondheim wharves, Gamle Bybro with walkers, birds, and chimney smoke at 6 °C or below), Tjern (forest tarn with ducks during the day), Munkegata (looking south from Torvet in Trondheim), and New York (a brick Manhattan side street framing the Empire State Building). At −4 °C or below, water scenes freeze over with skaters on Nidelva and a roe deer on the tarn. From 20 December to 4 January, seasonal lighting is enabled.

| Fjord | Bryggene | Tjern | Munkegata | New York |
| --- | --- | --- | --- | --- |
| ![Fjord animated preview](previews/fjord.gif) | ![Bryggene animated preview](previews/bryggene.gif) | ![Tjern animated preview](previews/tjern.gif) | ![Lamplight reflected in puddles on Torvet](previews/munkegata.gif) | ![Rainy night in Manhattan](previews/new_york.gif) |

Munkegata requires version 0.4.0 or later of both the engine and the Noctalia plugin. New York is a free engine scene; it is not yet in the production Noctalia menu.

## Install in Noctalia

The engine and artwork live in this repository so they can be built, tested, and released independently. The companion Noctalia catalog in [`ovestokke/noctalia-plugins`](https://github.com/ovestokke/noctalia-plugins) bundles the prebuilt static Linux binaries (`x86_64` and `aarch64`) from GitHub Actions, so you do not need Rust or Cargo to install it:

```sh
noctalia msg plugins source add ovestokke git \
  https://github.com/ovestokke/noctalia-plugins
noctalia msg plugins enable ovestokke/pixel-weather
```

Add the Pixel Weather widget in Noctalia's bar editor, then open Settings → Plugins → Pixel Weather to choose a scene motif, pick Celsius or Kelvin, set your coordinates (optional), and turn on MET Norway forecasts.

To update later:

```sh
noctalia msg plugins update ovestokke
```

## Previews

| Bryggene (night snow) | Fjord (Kelvin) |
| --- | --- |
| ![Bryggene night snow](previews/bryggene-snow.png) | ![Fjord in Kelvin](previews/fjord-kelvin.png) |

## Prebuilt releases

Signed `v*` tags trigger [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds and tests statically linked musl executables on native `ubuntu-24.04` (`x86_64`) and `ubuntu-24.04-arm` (`aarch64`) runners and publishes them to [GitHub Releases](https://github.com/ovestokke/pixel-weather/releases):

- `pixel-weather-linux-x86_64`
- `pixel-weather-linux-aarch64`
- `SHA256SUMS`, `VERSION`, `LICENSE`, `THIRD-PARTY-NOTICES.txt`
- `pixel-weather-linux-release.tar.gz`

[`ovestokke/noctalia-plugins`](https://github.com/ovestokke/noctalia-plugins) syncs new releases into `pixel-weather/bin/` automatically via GitHub Actions.

## CLI and protocol

```sh
pixel-weather SOCKET_PATH MOTIF|auto [--lat LAT --lon LON] \
  [--country CODE] [--region CODE|NAME] [--city NAME] \
  [--status] [--place-label LABEL] [--hud-locale en|nb] [--temp-unit c|k] \
  [--offline | --fixture | --met-user-agent UA]
pixel-weather --capabilities
```

- `MOTIF` is `fjord`, `bryggene`, `tjern`, `munkegata`, `new_york`, or `auto` (selects a released scene via `SceneRegistry::select` without geocoding or network lookups; defaults to `tjern` when no location matches or no coordinates are given).
- `pixel-weather --capabilities` prints a JSON capability object (`version`, `auto_scene`, `scenes`) and exits `0` without opening a socket or touching MET/cache.
- `--lat` and `--lon` must be given together and always control weather, solar/lunar lighting, and status coordinates (never replaced by a scene's viewpoint). There is no hardcoded default location: when omitted, the scene renders its reference artwork, status `latitude`/`longitude` are `null`, and MET is not queried until the client supplies coordinates.
- `--country`, `--region`, and `--city` are optional explicit place metadata for `auto`. `--place-label` is strictly HUD-only and never used for scene selection. Without `--country`, coordinates outside a scene's local radius fall back to `tjern`.
- `--temp-unit` accepts `c` (Celsius, default) or `k` (Kelvin). Fahrenheit is rejected.
- The Linux adapter serves a private `0600` `AF_UNIX` `SOCK_SEQPACKET` socket with a sealed (`F_SEAL_SHRINK | F_SEAL_GROW | F_SEAL_SEAL`) RGBA8 shared buffer at 512×380, one frame per client request. It exits and cleans up its socket files on disconnect, `SIGTERM`, or `SIGINT`.
- With `--status`, the engine writes `SOCKET_PATH.json` (version 1: active `scene_id`, current weather, 25 hourly points, 7-day samples, and active panel theme) and reads atomically written `SOCKET_PATH.hour` (`<unix-timestamp>` or `now`) to preview hours without restarting.
- MET Locationforecast 2.0 (`compact`) responses are preloaded from `$XDG_CACHE_HOME/pixel-weather` (default `~/.cache/pixel-weather`) before the first frame. `--offline` and `--fixture` never touch the network.

## Build and test from source

Requires Rust 1.88 or newer on Linux. Running the private-socket stream check also requires Python 3 and Pillow 12.1+.

```sh
cargo test --locked --release
cargo build --locked --release
python3 tools/check_stream.py
```

To build a static musl binary locally (requires `musl-tools` and the matching Rust musl target):

```sh
sh tools/build_linux_release.sh x86_64 target/release-musl-x86_64
```

See [`docs/motifs.md`](docs/motifs.md) for the pixel-art brief and palette rules.

## Embed the renderer

For an app whose Cargo manifest sits next to the `pixel-weather` checkout in a sibling project, use:

```toml
[dependencies]
pixel-weather-scenes = { path = "../pixel-weather/crates/scenes" }
```

`pixel_weather_scenes::registry()` returns the free scenes in display order. Each entry has a stable ID, display name, optional viewpoint, a factory and a native RGBA preview. See the [render loop example](crates/scenes/src/lib.rs). The app supplies the forecast and location; neither library contacts MET. Reuse the scene and frame buffer and scale with nearest-neighbour sampling.

A separate artwork library can depend on `pixel-weather-core` alone and register `SceneDescriptor` values in the app's registry. Use the same checkout or Git revision for both crates so they share one `Scene` trait. Keep platform bindings and purchase checks in the app.

To cross-compile the Rust libraries without an Android SDK or NDK:

```sh
rustup target add aarch64-linux-android
cargo build --locked --release --target aarch64-linux-android -p pixel-weather-scenes
```

This builds Rust libraries, not a JNI shared library or APK.

### Snow on the ground

Keep one `GroundState` checkpoint per location. `snow_mm()` is the **water equivalent**, not snow depth. Supply `GroundInterval` values in chronological order, with UTC seconds, temperature in °C, precipitation type and a rate in mm/h. For a six-hour total, divide by six. `Conditions::intensity` is only for animation.

```rust
let ground = base.at(selected_unix, intervals.iter().copied()).unwrap();
scene.set_weather_with_ground(sky, conditions, ground);
```

Use the same `base` for every preview, including a return to the current hour. `at` returns `None` before the checkpoint; use an older checkpoint for those times. Persist only elapsed weather, never a preview. Restore with `GroundState::new(saved.at_unix(), saved.snow_mm())`. Gaps hold the last value. See the [tested replay example](crates/core/src/ground.rs).

This is a visual estimate, not a snow-depth observation. At −3 °C, 1 mm/h of snow produces continuous cover after five hours. More snow delays the thaw. Dry cold preserves deposits but never adds snow. Warmth and rain reduce the stored amount. `set_weather` without history assumes bare ground. `Conditions::frozen` controls ice independently.

The Linux adapter saves a checkpoint in the per-location MET cache and uses hourly rates for the forecast picker. It starts bare without usable history and does not extrapolate a single hourly rate across missing hours. Munkegata and New York show growing patches; the other motifs tint selected terrain colors. To preview a clear day after snow, run `target/release/examples/dump_motif_weather munkegata clear 1 --snow-mm 4` (raw RGBA8 on stdout).

## Repository layout

- `crates/core/` — scene API, registry, lighting, weather effects, HUD and panel colors.
- `crates/scenes/` — free scenes, catalog and rendering tests.
- `crates/linux/` — Noctalia pixel-stream executable and MET client.
- `src/lib.rs` — compatibility exports for the original `pixel_weather` crate.
- `assets/<motif>/` — embedded indexed layers and palettes for `fjord`, `bryggene`, `tjern`, `munkegata`, and `new_york`.
- `previews/` — animated GIF and static PNG previews of the motifs.
- `tools/` — private-socket stream test (`check_stream.py`), static release builder, and license notice collector.

## License and credits

MIT licensed; see [`LICENSE`](LICENSE).

Weather data comes from [MET Norway](https://www.met.no/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) and is subject to the [MET API Terms of Service](https://api.met.no/doc/TermsOfService).

All code and pixel art are original and MIT licensed, conceptually inspired by an X/Twitter post by Aaditya Chowdhury.
