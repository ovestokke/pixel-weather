#!/usr/bin/env python3
"""Check integer 3× grid, palette size and alpha of PNG exports."""
from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image, ImageOps

MAX_COLORS = 32


def audit(path: Path, write_gray: bool = False) -> bool:
    with Image.open(path) as source:
        image = source.convert("RGBA")
    if image.size != (768, 768):
        print(f"FAIL {path.name}: expected 768×768, got {image.size}")
        return False
    pixels = image.load()
    colors = set()
    semi_transparent = 0
    bad_blocks = 0
    for by in range(256):
        for bx in range(256):
            first = pixels[bx * 3, by * 3]
            colors.add(first)
            if 0 < first[3] < 255:
                semi_transparent += 1
            for dy in range(3):
                for dx in range(3):
                    if pixels[bx * 3 + dx, by * 3 + dy] != first:
                        bad_blocks += 1
    ok = len(colors) <= MAX_COLORS and not semi_transparent and not bad_blocks
    print(f"{'PASS' if ok else 'FAIL'} {path.name}: {len(colors)} colours, {bad_blocks} nonuniform 3× blocks, {semi_transparent} translucent art pixels")
    if write_gray:
        native = image.resize((256, 256), Image.Resampling.NEAREST).convert("RGB")
        ImageOps.grayscale(native).save(path.with_name(f"{path.stem}-gray.png"))
    return ok


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="*", type=Path)
    parser.add_argument("--write-gray", action="store_true", help="write native-resolution *-gray.png companions")
    args = parser.parse_args()
    paths = args.paths or [
        Path(__file__).resolve().parents[1] / "previews" / f"{name}.png"
        for name in ("sun", "day-rain", "dusk", "night")
    ]
    raise SystemExit(0 if all(audit(path, args.write_gray) for path in paths) else 1)
