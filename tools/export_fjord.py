#!/usr/bin/env python3
"""Export fjord layers and optionally compare every native Rust frame to Pillow."""
import argparse
import math
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True  # Leave the reference snapshot untouched.
sys.path.insert(0, str(ROOT / 'prototype' / 'tools'))
import landscapes

WIDTH, HEIGHT = landscapes.SIZE
HORIZON = 118


def export():
    assets = ROOT / 'assets' / 'fjord'
    assets.mkdir(parents=True, exist_ok=True)
    skyline = None

    def capture(scene, horizon, colors, bands, light, t):
        nonlocal skyline
        assert horizon == HORIZON
        skyline = scene.image.crop((0, 0, WIDTH, horizon)).tobytes()
        scene.image.paste(255, (0, horizon, WIDTH, HEIGHT))

    with patch.object(landscapes.Scene, 'water', capture):
        for boat, phase in enumerate((0, math.pi / 2)):
            layer = landscapes.fjord(phase)
            assert layer.crop((0, 0, WIDTH, HORIZON)).tobytes() == skyline
            (assets / f'overlay-{boat}.idx').write_bytes(
                layer.crop((0, HORIZON, WIDTH, HEIGHT)).tobytes())
    (assets / 'skyline.idx').write_bytes(skyline)
    # Remove the baked sun and its gold cloud highlights from the weather layer.
    streaks = landscapes.Scene.streaks

    def neutral_clouds(scene, ink, *runs):
        streaks(scene, 6 if ink == 5 else ink, *runs)

    with (patch.object(landscapes.Scene, 'water', capture),
          patch.object(landscapes.Scene, 'oval'),
          patch.object(landscapes.Scene, 'streaks', neutral_clouds)):
        landscapes.fjord(0)
        (assets / 'skyline-no-sun.idx').write_bytes(skyline)
    assert len(layer.getpalette()) == 27 * 3
    (assets / 'palette.rgb').write_bytes(bytes(layer.getpalette()))


def check(binary):
    frames = landscapes.FRAMES
    raw = subprocess.check_output([binary.resolve(), str(frames)])
    size = WIDTH * HEIGHT * 4
    assert len(raw) == size * frames
    for i in range(frames):
        reference = landscapes.fjord(math.tau * i / frames).convert('RGBA')
        actual = Image.frombytes('RGBA', landscapes.SIZE, raw[i * size:(i + 1) * size])
        if actual.tobytes() != reference.tobytes():
            diff = ImageChops.difference(reference.convert('RGB'), actual.convert('RGB')).getbbox()
            raise SystemExit(f'Frame {i}: differing area {diff or "alpha"}')
    print(f'{frames} frames match Pillow pixel for pixel (256×190 RGBA).')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    run = parser.add_mutually_exclusive_group(required=True)
    run.add_argument('--export', action='store_true')
    run.add_argument('--check', metavar='DUMP_BINARY', type=Path)
    args = parser.parse_args()
    if args.export:
        export()
    else:
        check(args.check)
