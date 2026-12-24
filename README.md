# Pixel Weather

Pixel-art weather engine with a platform-independent Rust renderer and a Linux adapter for Noctalia. Renders `fjord`, `bryggene` and `tjern` at 256×190 with live astronomical lighting, weather, frozen-water scenes, and optional Christmas decorations.

## Reference implementation

`prototype/` is the working snapshot from `ovestokke/noctalia-plugins` (c7ca0fe plus local changes on Iris). Preserve it for visual and performance comparisons. `prototype/tools/landscapes.py` is the current indexed renderer. `prototype/previews/landscapes/` contains the three native PNGs and animated exports. The older browser demo is a design reference, not the product. Run its tests with `cd prototype && npm test`. Run the original staging commands from `prototype/`, not the project root.

## Noctalia engine dependency

The companion plugin lives in [`ovestokke/noctalia-plugins`](https://github.com/ovestokke/noctalia-plugins). Noctalia v5.8.0 discovers Git plugin sources by cloning the repository's default branch (`HEAD`) and reading a root `catalog.toml` pointing to `<plugin>/plugin.toml`. Noctalia's `plugin.toml` `dependencies` list is informational only; Noctalia does not install external binaries itself.

To make the compiled Linux engine available without manual or local uploads (and using only `ovestokke/pixel-weather` and `ovestokke/noctalia-plugins`), GitHub Actions builds static Linux `x86_64` and `aarch64` executables on native Ubuntu runners and publishes them automatically as GitHub Release assets on signed `v*` tags:

- `pixel-weather-linux-x86_64`
- `pixel-weather-linux-aarch64`
- `SHA256SUMS`, `VERSION`, `LICENSE`, `THIRD-PARTY-NOTICES.txt`
- `pixel-weather-linux-release.tar.gz`

The Noctalia plugin can download and SHA-256-verify the matching release executable into its persistent `noctalia.pluginDataDir()` (or use an existing `pixel-weather` binary on Noctalia's `PATH`).

For local engine development or building from source on Linux (Rust 1.88 or later and a C toolchain), run:

```sh
cargo install --locked --path . --root "$PWD/target/noctalia-prefix"
```

This keeps a local test binary separate from any installed Noctalia plugin. Linux x86_64 was tested with Noctalia 5.8.0; native `aarch64` binaries are built and stream-tested on GitHub-hosted `ubuntu-24.04-arm` runners.

To review or share the engine source without the demos, run `cargo package --locked`. The `.crate` file contains the renderer, adapter, lockfile and the artwork needed to build the binary. This is an engine source archive, not a Noctalia catalog or a Cargo registry release. Use the full checkout for the Python reference tests and gallery tools.

## Artwork and motifs

See [Making a motif](docs/motifs.md) for the art brief, source locations, previews and reference checks. [AGENTS.md](AGENTS.md) points coding agents to this workflow. All three reference motifs (`fjord`, `bryggene` and `tjern`) are implemented in Rust with 80-frame pixel-exact reference checks, live weather, frozen-water states (`<= -4 °C`), and Christmas details.

## Build and test the motifs

The Rust library renders at 256×190 across `fjord`, `bryggene` and `tjern`. Each scene embeds its indexed reference layers and palette under `assets/<motif>/`. To regenerate the layers from Python, run `python3 tools/export_fjord.py --export`, `python3 tools/export_bryggene.py --export`, or `python3 tools/export_tjern.py --export`.

On Linux, build with Rust 1.88 or later. The reference checks also need Python and Pillow (12.1 or later).

```sh
cargo test --release
cargo build --release --bins --examples
python3 tools/export_fjord.py --check target/release/examples/dump_fjord
python3 tools/export_bryggene.py --check target/release/examples/dump_bryggene
python3 tools/export_tjern.py --check target/release/examples/dump_tjern
python3 tools/check_stream.py
```

The visual tests compare every RGBA pixel in all 80 frames of each Python loop (240 frames total). The stream test uses a private socket and checks the handshake, shared buffer, 2× output, all three motifs, `SIGTERM` cleanup, and status/fixture modes. It does not launch Noctalia or touch an installed plugin.

Run `target/release/pixel-weather SOCKET_PATH MOTIF` (`fjord`, `bryggene`, or `tjern`) with a socket path that does not exist in a private runtime directory. The producer waits up to five seconds for a client.

## Local scene gallery

Build the gallery with Python, Pillow, Rust and FFmpeg with `libx264`:

```sh
python3 tools/build_gallery.py
python3 -m http.server 8766 --bind 127.0.0.1 --directory target/gallery
```

Open [localhost:8766](http://127.0.0.1:8766), or open `target/gallery/index.html` directly. The gallery shows all three landscapes and the fjord's weather demos. Bryggene and Tjern use the Python reference exports. The gallery does not fetch live weather data or require internet access at runtime.

## Weather, frost, and seasonal details

The adapter uses the current time and coordinates to calculate sun and moon positions. Every motif can show dawn, sunset, blue hour, night, cloud, fog, wind, rain, sleet, snow, thunderstorms, and frozen water (`<= -4 °C`). Weather, temperature frost, light, and seasonal decorations combine independently:

- **Frozen water (`<= -4 °C`):** calm ice replaces rippling reflections and rain rings. `fjord` freezes around a still sailboat; `tjern` shows an antlered roe buck on the frozen tarn; `bryggene` shows three ice skaters gliding on frozen Nidelva.
- **Christmas (20 December–4 January, system-local date):** warm lights on the spruce and sailboat in `fjord`, warm lights in the crooked pine in `tjern`, and a grand lit city Christmas tree on the quayside plus bridge lights in `bryggene`.

Heavy cloud and precipitation hide the sun and moon. The sun never appears below the horizon. These approximate astronomical positions are for the artwork, not precise rise/set predictions.

To make offline contact sheets and 2× animations for all motifs, build the release examples and run:

```sh
python3 tools/preview_motifs.py fjord tjern bryggene
```

Files go to `target/review/` (with an overview page at `target/review/index.html`). For fjord-only demos, `python3 tools/preview_weather.py --gif night --gif storm --gif snow --gif christmas` writes to `target/demo/`. Contact sheet captions require DejaVu Sans. The demos use fixed inputs and do not request weather data.

For a clear-sky solar and lunar path demo using Rome's coordinates, build the release examples and run `python3 tools/preview_rome_sky.py 2026-12-25`. The plot shows the geometric altitude calculated by the renderer. It is not an ephemeris or a live weather forecast.

### Live forecast

Live requests are opt-in. Read and accept the [MET API terms](https://api.met.no/doc/TermsOfService) before enabling them. Pass an identifying application user agent with a working contact address or project URL. The adapter truncates coordinates to four decimals and uses the same location for the forecast and lighting. Trondheim (63.4305, 10.3951) is the default.

```sh
target/release/pixel-weather SOCKET_PATH fjord --lat LAT --lon LON --status --place-label "STED" --met-user-agent "$MET_USER_AGENT"
```

`--place-label` draws the supplied place name, rounded Celsius temperature and wind over the sky using the scene's indexed palette. `--hud-locale en|nb` switches the wind labels and numeric punctuation; the standalone default is `nb`. The values follow the selected forecast point. Without a forecast it shows only the place name. Omit the flag for the original art-only output.

For a test without network or forecast-cache access, replace `--met-user-agent "$MET_USER_AGENT"` with `--offline` (astronomical lighting only) or `--fixture` (example rain forecast). Both explicit modes ignore `PIXEL_WEATHER_MET_USER_AGENT`. The standalone CLI also accepts defaults via `PIXEL_WEATHER_LAT`, `PIXEL_WEATHER_LON` and `PIXEL_WEATHER_MET_USER_AGENT`; the plugin passes its user's choices explicitly.

`--status` writes `SOCKET_PATH.json` atomically on status changes, after the first frame request. It removes the status and selection files when the stream closes. Status v1 reports `source` (`offline`, `fixture` or `met`), `state` (`disabled`, `fixture`, `loading`, `fresh`, `cached`, `stale` or `unavailable`), `latitude`, `longitude`, `updated_at_unix`, `weather`, `hourly` and `selected_at_unix`. `weather` is the current forecast or null. `hourly` starts with the current forecast (when available) and lists actual forecast points over the next 24 hours. It does not fill gaps.

`theme` carries `surface`, `raised`, `foreground`, `muted`, `temperature`, `precipitation`, `selection` and `divider` as `#RRGGBB` colors. These come from the palette used in the scene, including when previewing another hour. Noctalia uses the colors for the hour chart and the seven-day row without changing the system theme.

`daily_samples` carries the original forecast points from the same cache over approximately eight days: `forecast_at_unix`, `temperature_c` and `symbol_code`. Noctalia groups them by its system-local day for the seven-day row. The low and high are the minimum and maximum forecast points available that day, not exact daily extremes. The row neither requests more data nor changes the selected hour.

Each hourly forecast point has `forecast_at_unix`, `temperature_c`, `wind_mps`, `wind_from_deg`, `precipitation_mm_per_hour` and `symbol_code`. Wind direction indicates where the wind comes from (north = 0°). It can be null, including when the engine reuses an older cache that predates that field. The engine does not refresh such a cache ahead of `Expires` to fill in the missing direction.

Times are UTC Unix seconds. To preview a point from `hourly`, write its `forecast_at_unix` as text to `SOCKET_PATH.hour`. Write `now` or remove the file to return to current conditions. Unknown timestamps fall back to current conditions. The engine acknowledges the active timestamp in `selected_at_unix` (null for current conditions). The request is read on the next requested frame. It does not update `weather`, restart the stream or trigger a MET request. Noctalia polls briefly for the acknowledgement after a click, then returns to second ticks.

The adapter starts MET Locationforecast 2.0 (`compact`) requests in the background after the first frame request, while loading any existing local cache before the first frame so reopening does not flash clear sky. It uses the forecast period covering the current time, with a fallback from one-hour to six- or twelve-hour periods. The cache is stored under `$XDG_CACHE_HOME/pixel-weather` (default: `~/.cache/pixel-weather`). Requests respect `Expires`, `Cache-Control`, and `Retry-After`, reuse `Last-Modified` in `If-Modified-Since`, cap cache timestamps against clock skew, and back off on failures. The renderer uses recent cached data during outages; if live requests are disabled or no usable forecast is available, only the astronomical lighting applies. Forecast parsing and cache behaviour are tested against a local HTTP server. A live Trondheim request on Iris returned a forecast, and reopening reused the fresh cache without another request.

Weather data from the [Norwegian Meteorological Institute](https://www.met.no/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Pixel Weather converts the forecast into its own visual states. On Iris, a 12-second private run with a cached thunderstorm fixture used 0.25% of one logical CPU and 4.87 MiB RSS at about 12 fps. This did not measure a network refresh.

### Original fjord measurements

Before the weather work, one 20-second run of each fjord producer was measured with the same private client. CPU is expressed as a percentage of one logical CPU. RSS is sampled while the producer is active. Request-to-frame time includes the frame-rate limiter.

| Producer | Frames/s | CPU | RSS | Request-to-frame median / p95 |
| --- | ---: | ---: | ---: | ---: |
| Rust release | 12.02 | 0.206% | 3.68 MiB | 83.41 / 84.21 ms |
| Python reference | 8.38 | 1.762% | 24.21 MiB | 119.98 / 120.91 ms |

Measure the current adapter with `python3 tools/check_stream.py --seconds 20`. Add `--prototype` to measure the Python reference.

## Static Linux release artifacts

[`tools/build_linux_release.sh`](tools/build_linux_release.sh) builds one statically linked musl executable for Linux `x86_64` or `aarch64` with a C compiler for that target. [`tools/release_notices.py`](tools/release_notices.py) collects the locked Cargo dependency notices and runtime notices (set `MUSL_COPYRIGHT` and `COMPILER_COPYRIGHT` on non-Debian distributions). The workflow [Static Linux release](.github/workflows/release.yml) runs `cargo test --release`, verifies all 80 reference fjord frames, builds both architectures on native Ubuntu runners (`ubuntu-24.04` and `ubuntu-24.04-arm`), runs full private-socket smoke, `SIGTERM`, status/fixture and pacing checks, and assembles a deterministic bundle with `LICENSE`, `VERSION`, `THIRD-PARTY-NOTICES.txt`, and `SHA256SUMS`. On pushes to `main` or manual **Run workflow**, it uploads workflow artifacts only; on a signed annotated `v*` tag matching `Cargo.toml`, its `release` job publishes the verified assets as a GitHub Release without overwriting any existing tag release.

Test the file layout locally with `sh tools/build_linux_release.sh x86_64 target/release-musl-x86_64` where `musl-gcc` and Rust's musl standard library are installed. A cross build needs a target-specific C compiler and linker; the script compiles C with `MUSL_CC` and links with `TARGET_LINKER`. Local binaries under `target/` are for verification only and are never uploaded manually.

## Milestone scope

- Port the fjord at 256×190 with a small, platform-independent Rust renderer. Keep whole-pixel motion and the restrained palette. No graph, text or fixture badge. Compare fixed frames against Python before porting Bryggene and Tjern.
- Build the Linux adapter as `pixel-weather`. CLI: `pixel-weather SOCKET_PATH MOTIF`, where MOTIF is `fjord`, `bryggene` or `tjern`. See `prototype/noctalia/stream.py` for the working Noctalia 5.8.0 pixel-stream v1 protocol: SOCK_SEQPACKET, sealed memfd, RGBA8, one frame per request, nearest-neighbour 2× output (512×380). Exit on disconnect. Test with a private socket before testing with the shell.
- Compare CPU, RSS and frame timing in release mode. The Python helper used ~1.83% of one logical CPU and ~24 MiB RSS on Iris for Bryggene at 8.3 fps. Goals, not guarantees: <0.5% and <5 MiB at 12 fps, no process when closed.
- Port the weather-aware rendering to Bryggene and Tjern one scene at a time. See `prototype/DATA_PLAN.md` and `prototype/VISUAL_CONTRACT.md` for earlier design notes.

## Ownership

This repository owns the engine, artwork, previews, tests, and GitHub Actions engine releases. The companion plugin lives in `ovestokke/noctalia-plugins`. The copied Luau and Python files under `prototype/` are reference material only.
