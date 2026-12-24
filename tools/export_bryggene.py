#!/usr/bin/env python3
"""Export Bryggene layers and optionally compare every native Rust frame to Pillow."""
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
HORIZON = 126
BACKDROP_HEIGHT = 146


def export():
    assets = ROOT / 'assets' / 'bryggene'
    assets.mkdir(parents=True, exist_ok=True)
    backdrop = None

    def capture(scene, horizon, colors, bands, light, t):
        nonlocal backdrop
        assert horizon == HORIZON
        backdrop = scene.image.crop((0, 0, WIDTH, BACKDROP_HEIGHT)).tobytes()

    with patch.object(landscapes.Scene, 'water', capture):
        ref = landscapes.bryggene(0.0)
        backdrop_ref = bytes(backdrop)

    # Extract post-river foreground layers (water streaks + quayside) cleanly.
    orig_frombytes = Image.Image.frombytes

    def intercept_frombytes(self, data, *args, **kwargs):
        orig_frombytes(self, data, *args, **kwargs)
        # bryggene() calls s.image.frombytes(bytes(river)) right before the 3 water streaks + quay.
        self.paste(255, (0, 0, WIDTH, HEIGHT))

    with patch.object(Image.Image, 'frombytes', intercept_frombytes):
        post_river = landscapes.bryggene(0.0).crop((0, HORIZON, WIDTH, HEIGHT)).tobytes()

    # The 3 river streaks exclusively use inks {27, 29, 30}; the quayside exclusively uses {12, 15, 24}.
    water_streaks = bytes(b if b in (27, 29, 30) else 255 for b in post_river)
    quay_only = bytes(b if b not in (27, 29, 30, 255) else 255 for b in post_river)

    # Export a sunless backdrop for dynamic sky/weather mode (drop baked sun, sun cloud, and static birds).
    orig_oval = landscapes.Scene.oval
    orig_streaks2 = landscapes.Scene.streaks
    orig_line = landscapes.Scene.line

    def skip_sun_oval(scene, ink, *xy):
        if ink == 8:
            return
        orig_oval(scene, ink, *xy)

    def skip_sun_cloud(scene, ink, *runs):
        if ink == 6 and len(runs) == 12 and runs[0] == 89 and runs[1] == 85:
            return
        orig_streaks2(scene, ink, *runs)

    def skip_static_birds(scene, ink, *xy):
        if ink == 12 and len(xy) >= 4 and xy[0] in (135, 146) and xy[1] in (56, 62):
            return
        orig_line(scene, ink, *xy)

    with (
        patch.object(landscapes.Scene, 'water', capture),
        patch.object(landscapes.Scene, 'oval', skip_sun_oval),
        patch.object(landscapes.Scene, 'streaks', skip_sun_cloud),
        patch.object(landscapes.Scene, 'line', skip_static_birds),
    ):
        landscapes.bryggene(0.0)
        backdrop_no_sun = bytes(backdrop)

    # Ensure weather backdrop only uses indices 0..26 (remapping the river-base strip 27 -> 11)
    # and remap the lowest sky band (index 7 behind the distant hills, outside the houses)
    # to index 6 so indices 7 and 8 are strictly windows and church lights.
    bw = bytearray(11 if b == 27 else b for b in backdrop_no_sun)
    for y in range(80, 106):
        row = y * WIDTH
        for x in range(75, 151):
            if bw[row + x] == 7:
                bw[row + x] = 6
    backdrop_weather = bytes(bw)
    assert max(backdrop_weather) < 27
    assert max(b for b in quay_only if b != 255) < 27
    assert len(ref.getpalette()) == 32 * 3

    (assets / 'backdrop.idx').write_bytes(backdrop_ref)
    (assets / 'backdrop-weather.idx').write_bytes(backdrop_weather)
    (assets / 'water-streaks.idx').write_bytes(water_streaks)
    (assets / 'quay.idx').write_bytes(quay_only)
    (assets / 'palette.rgb').write_bytes(bytes(ref.getpalette()))
    print('Exported assets/bryggene/ (32-color ref palette, backdrop, backdrop-weather, water-streaks, quay).')


def check(binary):
    frames = landscapes.FRAMES
    raw = subprocess.check_output([binary.resolve(), str(frames)])
    size = WIDTH * HEIGHT * 4
    assert len(raw) == size * frames
    for i in range(frames):
        reference = landscapes.bryggene(math.tau * i / frames).convert('RGBA')
        actual = Image.frombytes('RGBA', landscapes.SIZE, raw[i * size:(i + 1) * size])
        if actual.tobytes() != reference.tobytes():
            diff = ImageChops.difference(reference.convert('RGB'), actual.convert('RGB')).getbbox()
            raise SystemExit(f'Frame {i}: differing area {diff or "alpha"}')
    print(f'Bryggene: {frames} frames match Pillow pixel for pixel (256×190 RGBA).')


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
