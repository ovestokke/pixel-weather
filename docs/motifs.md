# Making a Pixel Weather motif

Start with one scene and get the composition approved before porting its weather effects or moving to another scene. A motif is a layered 256×190 landscape, not an AI-generated screenshot of a widget.

## References on disk

| Motif | Still and animation | Engine status |
| --- | --- | --- |
| Fjord | [`fjord.png`](../prototype/previews/landscapes/fjord.png), [`fjord.gif`](../prototype/previews/landscapes/fjord.gif) | Rust, with live weather, light, frozen ice, and Christmas lights |
| Bryggene | [`bryggene.png`](../prototype/previews/landscapes/bryggene.png), [`bryggene.gif`](../prototype/previews/landscapes/bryggene.gif) | Rust, with live weather, light, frozen river with skaters, and Christmas tree |
| Tjern | [`tjern.png`](../prototype/previews/landscapes/tjern.png), [`tjern.gif`](../prototype/previews/landscapes/tjern.gif) | Rust, with live weather, light, frozen tarn with roe buck, and Christmas lights |

[`prototype/tools/landscapes.py`](../prototype/tools/landscapes.py) contains the original indexed drawings. Do not modify it or regenerate files under `prototype/`. Use the GIF to judge the movement and the native PNG to judge the pixel shapes. For a port, match the existing composition before redesigning it.

## Art brief for an agent

- Ask for the subject and which part of the scene should draw the eye. Use an existing motif or a reference the user provided. For new generated artwork, use the result as a concept draft: redraw or clean it on the native grid, and record the source and rights. Do not ship a resized concept image as finished pixel art.
- Draw on a **256×190** grid. Use crisp silhouettes, solid pixel clusters and a fixed palette of at most **32 visible colors per rendered state**. No anti-aliasing, interpolated scaling, gradient fills, glow, or full-screen flashes. Show at 1× and at 2× nearest-neighbour.
- Build the horizon and water relationship deliberately. Leave open sky for the location, wind and temperature overlay; do not bake these into the art. The scene needs to read in daylight, in a dark palette and behind weather.
- Animate only what changes: water, a boat, snow or rain. Use small whole-pixel steps. Keep shorelines, rooflines and tree trunks planted. A quiet scene should still look good with motion paused.
- Keep seasonal details anchored to the subject. A few steady lights on a tree or in a window are enough. Put them on a separate layer so they can be switched off. A calendar date is not a snow forecast.

## From drawing to engine

1. Save the editable drawing source with the engine, for example under `art/<motif>/`. Put generated runtime layers in `assets/<motif>/` and document their exporter, dimensions and palette. Do not use gallery exports as runtime assets. Fjord's example exporter is [`tools/export_fjord.py`](../tools/export_fjord.py).
2. Separate the sky and distant silhouettes, the water/reflection source, and opaque foreground. Leave the sun and moon out of the live sky asset. Draw the reflection and water effects below the foreground; draw airborne weather above it. Anchor optional decoration to foreground geometry and draw the HUD last.
3. Produce fixed examples: the reference/default view, clear day, twilight, clear night, rain, snow and any new seasonal layer on and off. Show one loop with motion and one sheet of stills. Demonstrate that previewing an hour changes the light and weather without changing the motif or restarting the stream.
4. Verify the original references and the native stream. For Fjord, `cargo build --release --bins --examples` followed by `python3 tools/export_fjord.py --check target/release/examples/dump_fjord` compares all 80 native reference frames. Run `cargo test --release` and `python3 tools/check_stream.py`. A new port should have its own fixed comparisons. Use the private socket for performance measurements before changing the Noctalia plugin.

Leave unreleased scenes out of the production plugin menu. Do not replace the user's active installation when presenting a motif for review.
