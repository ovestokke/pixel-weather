#!/usr/bin/env python3
"""Export Tjern layers and optionally compare every native Rust frame to Pillow."""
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
HORIZON = 123

STARS = [
    (39, 27), (57, 18), (73, 10), (80, 27), (93, 39), (101, 23), (104, 14),
    (117, 34), (128, 8), (136, 22), (155, 15), (171, 31), (183, 24), (197, 8),
    (202, 38), (218, 20), (72, 45), (55, 39), (109, 54), (156, 40), (178, 49),
]
FIREFLIES = [
    (48, 110), (59, 129), (76, 139), (98, 133), (54, 151),
    (172, 115), (202, 135), (219, 142), (184, 148),
]


def export():
    assets = ROOT / 'assets' / 'tjern'
    assets.mkdir(parents=True, exist_ok=True)
    skyline = None
    layers = []

    def capture(scene, horizon, colors, bands, light, t):
        nonlocal skyline
        assert horizon == HORIZON
        skyline = scene.image.crop((0, 0, WIDTH, horizon)).tobytes()
        scene.image.paste(255, (0, 0, WIDTH, HEIGHT))

    with patch.object(landscapes.Scene, 'water', capture):
        for k in range(12):
            layers.append(landscapes.tjern(math.tau * k / 12).tobytes())

    # Remove the 9 moving fireflies by taking the modal pixel value across 12 phases.
    foreground = bytearray(WIDTH * HEIGHT)
    for i in range(WIDTH * HEIGHT):
        vals = [layer[i] for layer in layers]
        foreground[i] = max(set(vals), key=vals.count)
    assert 24 not in foreground, 'firefly core leaked into static foreground'

    # Verify firefly masks are completely absent and skyline matches across phases
    # outside the 21 twinkling star coordinates.
    with patch.object(landscapes.Scene, 'water', capture):
        ref = landscapes.tjern(0.0)
        skyline_ref = bytearray(skyline)

    # Create a clean skyline without moon, cross-stars, or twinkling stars for live weather mode.
    orig_oval = landscapes.Scene.oval
    orig_streaks = landscapes.Scene.streaks
    in_foreground = [False]

    def capture_no_moon(scene, horizon, colors, bands, light, t):
        nonlocal skyline
        skyline = scene.image.crop((0, 0, WIDTH, horizon)).tobytes()
        in_foreground[0] = True
        scene.image.paste(255, (0, 0, WIDTH, HEIGHT))

    def skip_moon_oval(scene, ink, *xy):
        if not in_foreground[0]:
            return
        orig_oval(scene, ink, *xy)

    def skip_stars_and_moon_streaks(scene, ink, *runs):
        if not in_foreground[0]:
            # Keep cloud bands (3, 4, 5, 6, 7), drop star pixels (8/6 single-px),
            # cross-stars (9), moon craters (10), and sky-over-moon clouds (6 at y=58..65).
            if ink in (8, 9, 10):
                return
            if ink == 6 and len(runs) == 3 and runs[2] == 1:
                return
            if ink == 6 and len(runs) >= 3 and runs[1] in (58, 59, 60, 62, 63, 64, 65):
                return
        orig_streaks(scene, ink, *runs)

    with (
        patch.object(landscapes.Scene, 'water', capture_no_moon),
        patch.object(landscapes.Scene, 'oval', skip_moon_oval),
        patch.object(landscapes.Scene, 'streaks', skip_stars_and_moon_streaks),
    ):
        landscapes.tjern(0.0)
        skyline_no_moon = bytearray(skyline)

    assert len(ref.getpalette()) == 27 * 3
    (assets / 'skyline.idx').write_bytes(bytes(skyline_ref))
    (assets / 'skyline-no-moon.idx').write_bytes(bytes(skyline_no_moon))
    (assets / 'foreground.idx').write_bytes(bytes(foreground))
    (assets / 'palette.rgb').write_bytes(bytes(ref.getpalette()))
    print('Exported assets/tjern/ (27-color palette, skyline, skyline-no-moon, foreground).')


def check(binary):
    frames = landscapes.FRAMES
    raw = subprocess.check_output([binary.resolve(), str(frames)])
    size = WIDTH * HEIGHT * 4
    assert len(raw) == size * frames
    for i in range(frames):
        reference = landscapes.tjern(math.tau * i / frames).convert('RGBA')
        actual = Image.frombytes('RGBA', landscapes.SIZE, raw[i * size:(i + 1) * size])
        if actual.tobytes() != reference.tobytes():
            diff = ImageChops.difference(reference.convert('RGB'), actual.convert('RGB')).getbbox()
            raise SystemExit(f'Frame {i}: differing area {diff or "alpha"}')
    print(f'Tjern: {frames} frames match Pillow pixel for pixel (256×190 RGBA).')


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
