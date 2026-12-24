#!/bin/sh
# Stage a separate, local-only path source. Do not publish this experiment.
set -eu
cd "$(dirname "$0")"
python3 -c 'from PIL import Image; print(Image.Resampling.NEAREST)' >/dev/null
root="${XDG_DATA_HOME:-$HOME/.local/share}/pixel-weather-dev"
mkdir -p "$root/pixel-weather"
cp plugin.toml panel.luau stream.py ../tools/landscapes.py "$root/pixel-weather/"
{ echo '[[plugin]]'; sed '/^\[\[panel\]\]/,$d' plugin.toml; echo 'deprecated = false'; } > "$root/catalog.toml"
noctalia plugins lint "$root/pixel-weather" >&2
printf '%s\n' "$root"
