# Pixel Weather

Pixel-art weather engine with a platform-independent Rust renderer and a Linux adapter for Noctalia. The first release renders the fjord at 256×190.

## Reference implementation

`prototype/` is the working snapshot from `ovestokke/noctalia-plugins` (c7ca0fe plus local changes on Iris). Preserve it for visual and performance comparisons. `prototype/tools/landscapes.py` is the current indexed renderer. `prototype/previews/landscapes/` contains the three native PNGs and animated exports. The older browser demo is a design reference, not the product. Run its tests with `cd prototype && npm test`. Run the original staging commands from `prototype/`, not the project root.

## Noctalia engine dependency

The separate [Noctalia plugin](https://github.com/ovestokke/noctalia-plugins/blob/pixel-weather-v0.1.0/pixel-weather/README.md) looks for `pixel-weather` on Noctalia's `PATH`. It does not bundle or download the executable. On Linux, use Rust 1.88 or later and a C toolchain to install the version required by the plugin:

```sh
cargo install --locked --git https://github.com/ovestokke/pixel-weather \
  --tag v0.1.0 --root "$HOME/.local" pixel-weather
"$HOME/.local/bin/pixel-weather" --version
```

Ensure `$HOME/.local/bin` is on the `PATH` Noctalia inherits when it starts. Then follow the plugin's instructions to add its source and enable it. If an older prototype with the same ID is already installed, resolve that conflict before enabling the new plugin. To remove this Cargo installation, run `cargo uninstall --root "$HOME/.local" pixel-weather`.

For development, run `cargo install --locked --path . --root "$PWD/target/noctalia-prefix"` in this checkout instead. This keeps the test binary separate from the user's installation. Linux x86_64 was tested with Noctalia 5.8.0. ARM64 has not been verified.

To review or share the engine source without the demos, run `cargo package --locked`. The `.crate` file contains the renderer, adapter, lockfile and the artwork needed to build the binary. This is an engine source archive, not a Noctalia catalog or a Cargo registry release. Use the full checkout for the Python reference tests and gallery tools.

## Artwork and new motifs

See [Making a motif](docs/motifs.md) for the art brief, source locations, previews and reference checks. [AGENTS.md](AGENTS.md) points coding agents to this workflow. Bryggene and Tjern have reference PNGs and loops, but are not Rust scenes yet.

## Build and test the fjord

The Rust library renders at 256×190. It embeds two versions of the skyline (with and without the reference sun), the reference palette, and two foreground layers from `assets/fjord/`. Rust draws the water and selects the boat position at runtime. To regenerate the layers from Python, run `python3 tools/export_fjord.py --export`.

On Linux, build with Rust 1.88 or later. The reference checks also need Python and Pillow (12.1 or later).

```sh
cargo test --release
cargo build --release --bins --examples
python3 tools/export_fjord.py --check target/release/examples/dump_fjord
python3 tools/check_stream.py
```

The visual test compares every RGBA pixel in all 80 frames of the Python loop. The stream test uses a private socket and checks the handshake, shared buffer, 2× output and cleanup after disconnect. It does not launch Noctalia or touch an installed plugin.

Run `target/release/pixel-weather SOCKET_PATH fjord` with a socket path that does not exist in a private runtime directory. The producer waits up to five seconds for a client. Only `fjord` is implemented; `bryggene` and `tjern` report that they have not been ported.

## Local scene gallery

Build the gallery with Python, Pillow, Rust and FFmpeg with `libx264`:

```sh
python3 tools/build_gallery.py
python3 -m http.server 8766 --bind 127.0.0.1 --directory target/gallery
```

Open [localhost:8766](http://127.0.0.1:8766), or open `target/gallery/index.html` directly. The gallery shows all three landscapes and the fjord's weather demos. Bryggene and Tjern use the Python reference exports. The gallery does not fetch live weather data or require internet access at runtime.

## Fjord weather

The adapter uses the current time and coordinates to calculate sun and moon positions. The fjord can show dawn, sunset, blue hour, night, cloud, fog, wind, rain, sleet, snow and thunderstorms. Weather and light combine independently. Heavy cloud and precipitation hide the sun and moon. The sun never appears below the horizon. These approximate astronomical positions are for the artwork, not precise rise/set predictions.

To make an offline contact sheet and a few animations, build the release examples and run:

```sh
python3 tools/preview_weather.py --gif night --gif storm --gif snow
```

The files go to `target/demo/`. Contact sheet captions require DejaVu Sans. The demo uses fixed inputs and does not request weather data. Add `--gif christmas` to preview the decorated fjord at night. In the Linux adapter, the foreground spruce and sailboat have warm lights from 20 December through 4 January inclusive, using the system-local date of the hour on screen. The overlay does not change forecast effects.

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

The adapter starts MET Locationforecast 2.0 requests in the background after the first frame request. It uses the forecast period covering the current time, with a fallback from one-hour to six- or twelve-hour periods. The cache is stored under `$XDG_CACHE_HOME/pixel-weather` (default: `~/.cache/pixel-weather`). Requests respect `Expires`, reuse `Last-Modified` in `If-Modified-Since`, and back off on failures. The renderer uses recent cached data during outages; if live requests are disabled or no usable forecast is available, only the astronomical lighting applies. Forecast parsing and cache behaviour are tested against a local HTTP server. A live Trondheim request on Iris returned a forecast, and reopening reused the fresh cache without another request.

Weather data from the [Norwegian Meteorological Institute](https://www.met.no/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Pixel Weather converts the forecast into its own visual states. On Iris, a 12-second private run with a cached thunderstorm fixture used 0.25% of one logical CPU and 4.87 MiB RSS at about 12 fps. This did not measure a network refresh.

### Original fjord measurements

Before the weather work, one 20-second run of each fjord producer was measured with the same private client. CPU is expressed as a percentage of one logical CPU. RSS is sampled while the producer is active. Request-to-frame time includes the frame-rate limiter.

| Producer | Frames/s | CPU | RSS | Request-to-frame median / p95 |
| --- | ---: | ---: | ---: | ---: |
| Rust release | 12.02 | 0.206% | 3.68 MiB | 83.41 / 84.21 ms |
| Python reference | 8.38 | 1.762% | 24.21 MiB | 119.98 / 120.91 ms |

Measure the current adapter with `python3 tools/check_stream.py --seconds 20`. Add `--prototype` to measure the Python reference.

## Static Linux release artifacts

[`tools/build_linux_release.sh`](tools/build_linux_release.sh) builds one statically linked musl executable for Linux `x86_64` or `aarch64` with a C compiler for that target. [`tools/release_notices.py`](tools/release_notices.py) collects the locked Cargo dependency notices and runtime notices. The workflow [Static Linux artifacts](.github/workflows/release.yml) builds both architectures on native Ubuntu runners and uploads a workflow artifact containing the two executables, `LICENSE`, `VERSION`, `THIRD-PARTY-NOTICES.txt`, and `SHA256SUMS`. It does not publish a release or upload to a registry. Start it with **Run workflow** on GitHub, by pushing to `main`, or by pushing a `v*` tag matching the package version.

Test the file layout locally with `sh tools/build_linux_release.sh x86_64 target/release-musl-x86_64` where `musl-gcc` and Rust's musl standard library are installed. A cross build needs a target-specific C compiler and linker; the script compiles C with `MUSL_CC` and links with `TARGET_LINKER`. In the release environment, both executables are run before upload. On Iris, an isolated Rust 1.88 musl build was also tested locally on x86_64 with a private socket. An aarch64 executable was cross-linked and its ELF header checked, but it was not executed. The GitHub-hosted workflow itself has not yet been run on GitHub.

## Milestone scope

- Port the fjord at 256×190 with a small, platform-independent Rust renderer. Keep whole-pixel motion and the restrained palette. No graph, text or fixture badge. Compare fixed frames against Python before porting Bryggene and Tjern.
- Build the Linux adapter as `pixel-weather`. CLI: `pixel-weather SOCKET_PATH MOTIF`, where MOTIF is `fjord`, `bryggene` or `tjern`. See `prototype/noctalia/stream.py` for the working Noctalia 5.8.0 pixel-stream v1 protocol: SOCK_SEQPACKET, sealed memfd, RGBA8, one frame per request, nearest-neighbour 2× output (512×380). Exit on disconnect. Test with a private socket before testing with the shell.
- Compare CPU, RSS and frame timing in release mode. The Python helper used ~1.83% of one logical CPU and ~24 MiB RSS on Iris for Bryggene at 8.3 fps. Goals, not guarantees: <0.5% and <5 MiB at 12 fps, no process when closed.
- Port the weather-aware rendering to Bryggene and Tjern one scene at a time. See `prototype/DATA_PLAN.md` and `prototype/VISUAL_CONTRACT.md` for earlier design notes.

## Ownership

This repository owns the engine, artwork, previews and tests. The companion plugin lives in `ovestokke/noctalia-plugins` and starts the separately installed `pixel-weather` executable from `PATH`. The copied Luau and Python files here are reference material only.
