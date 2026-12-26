# Making a Pixel Weather motif

Start with one scene and get the composition approved before porting its weather effects or moving to another scene. A motif is a layered 256×190 landscape, not a screenshot of a widget.

## Current motifs

| Motif | Preview | Engine status |
| --- | --- | --- |
| Fjord | [`fjord.png`](../previews/fjord.png), [`fjord.gif`](../previews/fjord.gif) | Sailboat and kayaker, live weather, light, frozen ice, and Christmas lights |
| Bryggene | [`bryggene.png`](../previews/bryggene.png), [`bryggene.gif`](../previews/bryggene.gif) | Gamle Bybro with walkers, birds, chimney smoke, frozen river with skaters, and Christmas tree |
| Tjern | [`tjern.png`](../previews/tjern.png), [`tjern.gif`](../previews/tjern.gif) | Forest tarn with ducks, live weather, light, frozen tarn with roe deer, and Christmas lights |
| Munkegata | [`munkegata.png`](../previews/munkegata.png), [`munkegata.gif`](../previews/munkegata.gif) | Torvet in Trondheim, with fair-weather walkers, streetlights, reflections in puddles, fog and winter ice |
| New York | [`new_york.png`](../previews/new_york.png), [`new_york.gif`](../previews/new_york.gif) | Manhattan side street with the Empire State Building, walkers, streetlights, puddles, winter ice and Christmas lights |

`python3 tools/munkegata.py` and `python3 tools/new_york.py` rebuild the indexed layers in `assets/munkegata/` and `assets/new_york/` and write the dry scenes at 1× and 2× to `target/munkegata/` and `target/new-york/`.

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

1. Store free runtime layers and palettes under `assets/<motif>/`. Implement `Scene` in `crates/scenes/src/<motif>.rs`. Declare the module and add its ID, name and optional viewpoint to `free_scenes!` in `crates/scenes/src/lib.rs`. Keep existing IDs stable. Update the catalog test and offline previews. External scene libraries can instead register a `SceneDescriptor` with `SceneRegistry::register` without editing the free catalog.
2. Separate the sky and distant silhouettes, the water and reflection source, and the opaque foreground. Leave the sun and moon out of the static sky asset. Draw water reflections below the foreground, airborne weather above it, optional seasonal lights anchored to foreground geometry, and the HUD last.
3. Verify with fixed examples across clear day, twilight, clear night, rain, snow, frozen water (`<= -4 °C`), and seasonal lights on and off.
4. Run `cargo test --release` and `python3 tools/check_stream.py` to check rendering, socket security, and performance before updating the Noctalia plugin.

Leave unreleased scenes out of the production plugin menu.
