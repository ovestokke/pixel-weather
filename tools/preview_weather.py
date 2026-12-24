#!/usr/bin/env python3
"""Make offline fjord previews from the Rust renderer, not from MET data."""
import argparse
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
MODES = {
    'clear': 'Klar dag', 'sunrise': 'Soloppgang', 'sunset': 'Solnedgang', 'blue-hour': 'Blåtimen',
    'night': 'Månenatt', 'rain-night': 'Nattregn', 'cloudy': 'Overskyet', 'fog': 'Tåke',
    'rain': 'Regn', 'storm': 'Tordenvær', 'sleet': 'Sludd', 'snow': 'Snø',
}
SIZE = 256, 190
BYTES = SIZE[0] * SIZE[1] * 4
BINARY = ROOT / 'target/release/examples/dump_fjord_weather'
OUT = ROOT / 'target/demo'


def frames(mode, count):
    raw = subprocess.check_output([BINARY, mode, str(count)])
    assert len(raw) == BYTES * count
    return [Image.frombytes('RGBA', SIZE, raw[i:i + BYTES]).convert('RGB')
            for i in range(0, len(raw), BYTES)]


def grid():
    w, h = SIZE
    caption = 24
    sheet = Image.new('RGB', (4 * w, 3 * (h + caption)), '#111a2b')
    pen = ImageDraw.Draw(sheet)
    font = ImageFont.truetype('DejaVuSans.ttf', 13)
    for i, (mode, label) in enumerate(MODES.items()):
        x, y = i % 4 * w, i // 4 * (h + caption)
        sheet.paste(frames(mode, 1)[0], (x, y))
        pen.text((x + 8, y + h + 4), label, fill='#e9e5d5', font=font)
    sheet.save(OUT / 'fjord-vaer.png')


def animation(mode):
    count = 115
    images = [im.resize((512, 380), Image.Resampling.NEAREST) for im in frames(mode, count)]
    duration = [10 * (round((i + 1) * 960 / count) - round(i * 960 / count)) for i in range(count)]
    images[0].save(OUT / f'fjord-{mode}.gif', save_all=True, append_images=images[1:],
                   duration=duration, loop=0, optimize=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--gif', choices=[*MODES, 'dark', 'wind', 'christmas'], action='append', default=[])
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    grid()
    for item in args.gif:
        animation(item)
