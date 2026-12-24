# Pixel weather: first animated visual prototype

The browser study and the [native Noctalia panel experiment](noctalia/README.md) are separate. The native panel streams animated 256×190 landscapes without a browser. It is not in the published catalog. Neither version fetches live weather.

The interaction study is based on the user's reference: <https://x.com/AadiChowdhury7/status/2135593746108387464>. It takes the animated scene, water/rain layers and direct hourly scrubbing as cues. The fjord composition, cabin, palettes, bitmap type and graph treatment are new. Reference video/images are not included in the repository.

## Run

From this directory:

```sh
python3 -m http.server 8765 --bind 127.0.0.1
```

Open <http://127.0.0.1:8765> in a modern browser. There are no runtime packages, remote fonts or network weather requests.

- Drag the 24 hourly bars. The selected hour changes immediately, while rain and water continue animating after release.
- Use the four scenario buttons for sun, bright day rain, dusk and dark night rain.
- Select the explicit midnight-sun or polar-night fixture to check the polar rules.
- Keyboard: Left/Right, PageUp/PageDown, Home and End on the graph.
- **Lukk kort** cancels the animation frame callback. Closing, scrolling out of view and hiding the browser tab all stop animation work; reopening resumes it. Reduced-motion preference starts the scene paused.

## Previews

`previews/` contains exports from the actual renderer:

- `overview.png`: all four states on one sheet
- `sun.png`, `day-rain.png`, `dusk.png`, `night.png`: 768×768 nearest-neighbour exports
- `trondheim.png`: Nordfjord motif with the Trondheim winter fixture (2026-12-24, local noon)
- `pixel-weather.gif` and `pixel-weather.mp4`: 8-second animated sequence, 8 fps
- `*-gray.png`: native-resolution value-readability checks

These are previews only. The running prototype never loads flat scene images or swaps images for weather types.

The preview images and MP4 are exports only. A local file path is not by itself viewable on another device; use the image attachments in chat or transfer the preview with your normal file viewer.

## Structure

```text
index.html, styles.css       runnable demo and native accessible controls
src/main.js                  selection, drag, keyboard and animation lifecycle
src/motifs/fjord.js          static Norwegian motif, split back/foreground
src/palettes.js              explicit day/overcast/twilight/night palettes
src/weather.js               celestial visibility, clouds, rain, glints and rings
src/graph.js                 hourly temperature/precipitation graph
src/font.js                  5×7 bitmap glyphs and large temperature digits
src/fixtures.js              hand-labelled visual fixtures, no live data
src/renderer.js              layer composition and HUD
VISUAL_CONTRACT.md           numeric pixel/art constraints
DATA_PLAN.md                 MET Locationforecast 2.0 + Sunrise 3.0 plan
```

The visual contract fixes the scene at 256×256 art pixels, 3× export scaling, at most 32 scene/UI palette entries per state and no translucent or off-grid effects.

## Verify

```sh
npm test
python3 tools/capture.py
python3 tools/audit.py
python3 tools/audit.py --write-gray
python3 tools/browser_smoke.py
```

`npm test` needs only Node.js. The browser/export tools use the locally installed Chromium, ffmpeg, Pillow and Python `websockets`; they do not install anything. Capture starts a temporary loopback server and Chromium profile, then removes both.

The pixel audit checks 3× grid uniformity, opaque pixels and the 32-colour limit; `--write-gray` additionally refreshes the native grayscale companions. The browser smoke test verifies immediate drag selection, cursor scope, continued animation after release, no frame activity after close, resume on reopen, keyboard selection and live-canvas colours.

## Current boundary

The native experiment tests rendering only. Live MET fetching, caching, place selection and production error handling remain open. See `DATA_PLAN.md` for the difference between the repository definitions and the installed host.
