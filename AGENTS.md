# Pixel Weather

This repository owns the Rust engine, artwork, and reference tests. The Noctalia plugin lives in `~/Projects/noctalia-plugins/pixel-weather/`. Do not modify that repository or an installed plugin from here unless the user explicitly asks. Do not publish or push a preview or release without approval.

## Artwork tasks

Read [Making a motif](docs/motifs.md) before creating or modifying a scene. Work on one motif at a time. Show the native scene and a nearest-neighbour preview before replacing approved artwork. Keep `prototype/` unchanged: it contains the Python references for Fjord, Bryggene, and Tjern, not production assets to edit.

Keep the art, astronomical lighting, forecast effects, seasonal details, and HUD separate. The same hour and conditions must render deterministically without MET or Noctalia. Do not put text, forecast charts, or plugin controls into landscape assets.
