# Data plan for a later Noctalia integration

The prototype deliberately makes **no network requests**. `src/fixtures.js` contains clearly labelled, hand-authored fixtures in the normalized shape the renderer consumes. This document is the plan for replacing those fixtures, not a claim that live MET integration is already implemented.

## One coordinate set and one local timeline

For a selected place, store latitude, longitude and an IANA timezone together. Use the same latitude/longitude in both requests:

```text
GET https://api.met.no/weatherapi/locationforecast/2.0/complete?lat={lat}&lon={lon}
GET https://api.met.no/weatherapi/sunrise/3.0/sun?lat={lat}&lon={lon}&date={localDate}&offset={localOffset}
```

Sunrise 3.0 returns one local date per `/sun` call; request a second date explicitly if the view needs two calendar days.

A real plugin should send an identifying MET-compliant `User-Agent`, honor `Expires` for forecast caching, reuse cached data on transient failure and avoid fetching while its panel is closed. Locationforecast `time` values are instants; display them in the selected place's timezone, not the machine's implicit timezone.

## Normalize Locationforecast 2.0

For each hourly `properties.timeseries` entry, read:

- `data.instant.details.air_temperature` → `temperature`
- `data.instant.details.cloud_area_fraction / 100` → `cloudCover`
- `data.instant.details.wind_speed` → `windSpeed`
- `data.next_1_hours.details.precipitation_amount` → `precipitation`
- `data.next_1_hours.summary.symbol_code` → `symbolCode` (document a coarser fallback if absent)

Keep the source timestamp and local offset. The visual fixtures use this normalized hourly shape with additional solar fields.

## Sunrise 3.0 and solar elevation

Sunrise supplies local solar events, not a replacement for an hourly solar-position calculation. Read `sunrise`, `sunset`, `solarnoon` and `solarmidnight` when present. At each forecast instant, calculate solar elevation for the **same coordinates** using a small, tested solar-position implementation. `solarElevation`, rather than the hour number, selects the day/twilight/night palette.

Sun position alone does not make a visible disc. The renderer requires all of these:

```text
solarElevation > 0
not polarNight
precipitation == 0
cloudCover < 0.75
```

Dense daylight cloud therefore stays bright without drawing a sun. Twilight below the horizon may have a warm horizon palette, but no disc. Clear night may draw a moon and stars; rain and dense cloud do not reuse the clear-night sky.

## Polar day and polar night

Missing sunrise/sunset events are expected near the poles and must not become fake events in the UI.

- **Polar day:** no sunset/sunrise pair, positive solar elevation at local midnight, and a 24-hour daylight state. Midnight can show the sun when weather permits.
- **Polar night:** no sunrise/sunset pair, negative solar elevation at local solar noon, and `polarNight = true`. It can never show a sun disc. If the calculated elevation reaches civil twilight (`-6° ≤ elevation < 0°`), the twilight palette may still be used to show that blue-hour light; deeper elevations use the night palette.
- **Transition days:** trust calculated elevation at each instant and any returned events; do not force the whole date into a polar flag.

The `midnight-sun` and `polar-night` fixtures exercise these invariants without relying on network responses. They are illustrative visual inputs, not validated astronomical observations.

## Native panel test (Noctalia 5.8.0)

The installed host exposes `ui.pixelStream` despite the older definitions below. The [local panel experiment](noctalia/README.md) uses it to stream all three landscapes. The host also supports pointer events on this view, unlike `ui.graph`. The next step is to drive the renderer from normalized weather state.

## Earlier API finding (browser prototype only)

The repository's `noctalia.d.luau` declares **plugin API 30**. It provides:

- `panel.setNeedsFrameTick(true)` and `onFrameTick(deltaMs)` for an open panel (API 18)
- normalized pointer callbacks on `ui.graph` (API 29)
- local-file `ui.image`
- `noctalia.http` for a future data service

It does **not** declare `ui.pixelStream` or another pixel-buffer/canvas primitive. Consequently this first visual prototype uses browser Canvas rather than pretending a Luau pixel-stream API exists. Re-rendering disk images through `ui.image` every animation tick would be an inefficient workaround and was not chosen.

`ui.graph` takes no clicks or drags: its pointer callbacks only report hover/pointer movement (`noctalia.d.luau:479`). A later native version should therefore use `ui.slider` for click-and-drag input (or hover-scrubbing on `ui.graph`), and either add/use a real host pixel-buffer primitive or choose a deliberately small set of pre-rendered sprite assets. `onOpen`/`onClose` must gate frame ticks. The motif, palette and weather modules are separated so that rendering technology can change without mixing weather data into the landscape.
