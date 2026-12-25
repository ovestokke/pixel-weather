# Making a Pixel Weather motif

Start with one scene and get the composition approved before porting its weather effects or moving to another scene. A motif is a layered 256×190 landscape, not a screenshot of a widget.

## Current motifs

| Motif | Preview | Engine status |
| --- | --- | --- |
| Fjord | [`fjord.png`](../previews/fjord.png), [`fjord.gif`](../previews/fjord.gif) | Sailboat and kayaker, live weather, light, frozen ice, and Christmas lights |
| Bryggene | [`bryggene.png`](../previews/bryggene.png), [`bryggene.gif`](../previews/bryggene.gif) | Gamle Bybro with walkers, birds, chimney smoke, frozen river with skaters, and Christmas tree |
| Tjern | [`tjern.png`](../previews/tjern.png), [`tjern.gif`](../previews/tjern.gif) | Forest tarn with ducks, live weather, light, frozen tarn with roe deer, and Christmas lights |
| Munkegata | [`munkegata.png`](../previews/munkegata.png), [`munkegata.gif`](../previews/munkegata.gif) | Torvet in Trondheim, with fair-weather walkers, streetlights, reflections in puddles, fog and winter ice |

`python3 tools/munkegata.py` rebuilds the indexed layers in `assets/munkegata/` and writes the dry scene at 1× and 2× to `target/munkegata/`.

Generate offline stills, native weather sheets with and without the HUD, and 2× GIFs in `target/review/munkegata/`:

```sh
cargo build --locked --release --example dump_motif_weather
python3 tools/preview_motifs.py munkegata
```

## Art brief

- Draw on a **256×190** grid. Use crisp silhouettes, solid pixel clusters, and at most **32 visible colors per rendered state**. Avoid anti-aliasing, interpolated scaling, gradient fills, glow, or full-screen flashes. Review at 1× and 2× nearest-neighbour.
- Leave open sky for the location, wind, and temperature overlay; do not bake text into the art. The scene must stay readable in daylight, at night, and behind weather.
- Animate only what moves: water, boats, wildlife, snow, or rain. Use small whole-pixel steps. Keep shorelines, rooflines, and tree trunks planted.
- Keep seasonal details anchored to the subject on a separate layer so they can be switched off.

## Adding a motif to the engine

1. Store runtime layers and palettes under `assets/<motif>/`.
2. Separate the sky and distant silhouettes, the water and reflection source, and the opaque foreground. Leave the sun and moon out of the static sky asset. Draw water reflections below the foreground, airborne weather above it, optional seasonal lights anchored to foreground geometry, and the HUD last.
3. Verify with fixed examples across clear day, twilight, clear night, rain, snow, frozen water (`<= -4 °C`), and seasonal lights on and off.
4. Run `cargo test --release` and `python3 tools/check_stream.py` to check rendering, socket security, and performance before updating the Noctalia plugin.

Leave unreleased scenes out of the production plugin menu.
