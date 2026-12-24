# Pixel Weather: local Noctalia panel

Tested on Iris with Linux, Noctalia 5.8.0, Python 3 and Pillow. This is a rendering test, not a forecast. The three scenes have fixed lighting. No browser, GIF playback, network service or bar changes are needed.

From the repository root, stage a local copy and enable it once:

```sh
root=$(sh pixel-weather/noctalia/stage.sh) &&
  noctalia msg plugins source add pixel-weather-dev path "$root" &&
  noctalia msg plugins enable ovestokke/pixel-weather
```

Open one panel at a time. Close it before choosing another scene.

```sh
noctalia msg panel-open ovestokke/pixel-weather:panel fjord
noctalia msg panel-close ovestokke/pixel-weather:panel
noctalia msg panel-open ovestokke/pixel-weather:panel bryggene
noctalia msg panel-close ovestokke/pixel-weather:panel
noctalia msg panel-open ovestokke/pixel-weather:panel tjern
```

To refresh the local copy, disable the plugin, rerun `sh pixel-weather/noctalia/stage.sh`, then enable it again. The staging directory is `${XDG_DATA_HOME:-$HOME/.local/share}/pixel-weather-dev`. To unregister:

```sh
noctalia msg plugins disable ovestokke/pixel-weather
noctalia msg plugins source remove pixel-weather-dev
```

`panel.luau` starts one producer per opening. `stream.py` draws `tools/landscapes.py` directly at 256×190 and doubles pixels before upload to avoid texture smoothing. The panel reserves 14 px of host padding on each side. The [v1 protocol](https://github.com/noctalia-dev/noctalia/blob/v5.8.0/src/ipc/pixel_stream_client.h) uses an AF_UNIX sequenced-packet socket and a shrink-sealed shared RGBA buffer. Noctalia requests each new frame after consuming the last one. The producer caps drawing at about 8.3 fps, exits on disconnect and times out after five seconds without a request. Luau frame ticks are only used during startup.
