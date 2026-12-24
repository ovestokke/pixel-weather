# Pixel Weather

Animated Norwegian pixel-art weather engine written in Rust for [Noctalia](https://noctalia.dev/) (Linux `x86_64` and `aarch64`).

Renders three 256×190 scenes — **Fjord**, **Bryggene**, and **Tjern** — scaled 2× (512×380) with astronomical lighting, live [MET Norway](https://www.met.no/) weather, frozen-water scenes at `<= -4 °C`, and seasonal Christmas lights from 20 December to 4 January.

| Fjord | Bryggene | Tjern |
| --- | --- | --- |
| ![Fjord](prototype/previews/landscapes/fjord.gif) | ![Bryggene](prototype/previews/landscapes/bryggene.gif) | ![Tjern](prototype/previews/landscapes/tjern.gif) |

## Install in Noctalia

The companion Noctalia plugin lives in [`ovestokke/noctalia-plugins`](https://github.com/ovestokke/noctalia-plugins) and ships prebuilt static Linux binaries (`x86_64` and `aarch64`) built in GitHub Actions. No Rust toolchain or manual compilation is required:

```sh
noctalia msg plugins source add ovestokke git \
  https://github.com/ovestokke/noctalia-plugins
noctalia msg plugins enable ovestokke/pixel-weather
```

Add the **Pixel Weather** bar widget in Noctalia's bar editor, then open **Settings → Plugins → Pixel Weather** to choose a motif (`fjord`, `bryggene`, or `tjern`), set your location (or follow Noctalia's location), and enable MET Norway forecasts.

To update later:

```sh
noctalia msg plugins update ovestokke
```

## Features

- **Three motifs:** `fjord` (coastal fjord with sailboat and calm-weather kayaker), `bryggene` (Trondheim wharves along Nidelva with bridge walkers, gliding birds, and chilly-weather chimney smoke), and `tjern` (forest tarn with daytime ducks and evening fireflies).
- **Live weather and lighting:** real sun/moon elevation and twilight for your coordinates, plus clouds, rain, snow, fog, thunder, and wind-driven waves from MET Norway Locationforecast 2.0 (`compact`).
- **Temperature units:** supports **Celsius** (`--temp-unit c`, default) and **Kelvin** (`--temp-unit k`, e.g. `277K`). Fahrenheit is intentionally forbidden.
- **Winter & holiday states:** below −4 °C the water freezes (quiet ice on the fjord, ice skaters on Nidelva, roe deer on the tarn); from 20 December to 4 January seasonal holiday lights appear.
- **Interactive hour preview:** clicking any hour bar in Noctalia switches the scene to that forecast hour immediately without restarting the process or making new network requests.
- **Low overhead:** runs only while the panel is open (~0.2–0.3% of one CPU core, ~4–5 MiB RSS at 12 fps), disconnects and cleans up on panel close or `SIGTERM`/`SIGINT`.

## Prebuilt releases

Signed `v*` tags trigger [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds and tests statically linked musl binaries on native `ubuntu-24.04` (`x86_64`) and `ubuntu-24.04-arm` (`aarch64`) runners and publishes them to [GitHub Releases](https://github.com/ovestokke/pixel-weather/releases):

- `pixel-weather-linux-x86_64`
- `pixel-weather-linux-aarch64`
- `SHA256SUMS`, `VERSION`, `LICENSE`, `THIRD-PARTY-NOTICES.txt`
- `pixel-weather-linux-release.tar.gz`

[`ovestokke/noctalia-plugins`](https://github.com/ovestokke/noctalia-plugins) syncs new engine releases into its `pixel-weather/bin/` bundle automatically via GitHub Actions.

## CLI & protocol

```sh
pixel-weather SOCKET_PATH MOTIF [--lat LAT --lon LON] [--status] \
  [--place-label LABEL] [--hud-locale en|nb] [--temp-unit c|k] \
  [--offline | --fixture | --met-user-agent UA]
```

- `MOTIF`: `fjord`, `bryggene`, or `tjern`.
- `--lat` and `--lon` must be provided together as a pair.
- `--temp-unit`: `c` (Celsius, default) or `k` (Kelvin). Passing `f`/`fahrenheit` is rejected.
- **Pixel stream v1:** serves a private `0600` `AF_UNIX` `SOCK_SEQPACKET` socket with a sealed (`F_SEAL_SHRINK | F_SEAL_GROW | F_SEAL_SEAL`) RGBA8 shared memory buffer at 512×380, one frame per client request.
- **Status & hour selection (`--status`):** writes `SOCKET_PATH.json` with current weather, 25 hourly points, 7-day samples, and the active panel theme palette; reads atomically written `SOCKET_PATH.hour` (`<unix-timestamp>` or `now`) to preview hours.
- **MET cache:** preloads any cached forecast from `$XDG_CACHE_HOME/pixel-weather` (default `~/.cache/pixel-weather`) before the first frame, respects `Expires`, `Cache-Control`, `Retry-After`, and `If-Modified-Since`, and never makes network requests in `--offline` or `--fixture` mode.

## Build and test from source

Requires Rust 1.88 or newer on Linux. Running the pixel-exact reference checks also requires Python 3 and Pillow 12.1+.

```sh
cargo test --release
cargo build --release --bins --examples
python3 tools/export_fjord.py --check target/release/examples/dump_fjord
python3 tools/export_bryggene.py --check target/release/examples/dump_bryggene
python3 tools/export_tjern.py --check target/release/examples/dump_tjern
python3 tools/check_stream.py
```

Build a static musl release locally (requires `musl-tools` and the matching Rust musl target):

```sh
sh tools/build_linux_release.sh x86_64 target/release-musl-x86_64
```

See [`docs/motifs.md`](docs/motifs.md) for the artwork brief, palette rules, and how to add or modify motifs.

## Repository layout

- `src/` — platform-independent Rust renderer, astronomical/weather logic, MET client, and Linux pixel-stream adapter.
- `assets/<motif>/` — embedded indexed artwork layers and palettes for `fjord`, `bryggene`, and `tjern`.
- `tools/` — reference pixel checks, private-socket stream test (`check_stream.py`), static release build scripts, and third-party license collector.
- `prototype/` — preserved Python reference renderer and preview exports used by the pixel-exact regression tests.

## Attribution and license

MIT licensed — see [`LICENSE`](LICENSE). All code and pixel artwork in this repository are 100% original.

The initial concept of a live pixel-art weather landscape following the sky and forecast was inspired by an X/Twitter post by [Aaditya Chowdhury](https://x.com/AadiChowdhury7).

Weather data from the [Norwegian Meteorological Institute](https://www.met.no/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). See the [MET API Terms of Service](https://api.met.no/doc/TermsOfService).
