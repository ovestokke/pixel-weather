#!/usr/bin/env python3
"""Build the local, offline scene gallery into target/gallery."""
from html import escape
from pathlib import Path
import shutil
import subprocess

from PIL import Image

from preview_weather import BINARY, BYTES, MODES, ROOT, SIZE

OUT = ROOT / 'target/gallery'
WEB = ROOT / 'web'
PROTOTYPE = ROOT / 'prototype/previews/landscapes'


def encode(target: Path, inputs: list[str], pixels: bytes | None = None):
    subprocess.run([
        'ffmpeg', '-hide_banner', '-loglevel', 'error', '-y', *inputs,
        '-vf', 'scale=512:380:flags=neighbor', '-an', '-c:v', 'libx264',
        '-pix_fmt', 'yuv420p', '-crf', '15',
        '-preset', 'fast', '-threads', '2', '-movflags', '+faststart', target,
    ], input=pixels, check=True)


def rust_scene(mode):
    pixels = subprocess.check_output([BINARY, mode, '115'])
    assert len(pixels) == 115 * BYTES
    poster = subprocess.check_output([BINARY, mode, '1']) if mode == 'storm' else pixels[:BYTES]
    Image.frombytes('RGBA', SIZE, poster).convert('RGB').save(OUT / 'media' / f'{mode}.png')
    encode(OUT / 'media' / f'{mode}.mp4', [
        '-f', 'rawvideo', '-pixel_format', 'rgba', '-video_size', '256x190',
        '-framerate', '12', '-i', 'pipe:0',
    ], pixels)


def prototype_scene(mode):
    shutil.copyfile(PROTOTYPE / f'{mode}.png', OUT / 'media' / f'{mode}.png')
    encode(OUT / 'media' / f'{mode}.mp4', ['-ignore_loop', '1', '-i', str(PROTOTYPE / f'{mode}.gif')])


def figure(dom_id, mode, title, caption='', weather=False):
    heading = 'h3' if weather else 'h2'
    lazy = ' loading="lazy"' if weather else ''
    note = f'\n          <p>{caption}</p>' if caption else ''
    return f'''<figure>
          <video controls loop muted playsinline preload="none"{lazy} width="512" height="380"
                 poster="media/{mode}.png" aria-labelledby="{dom_id}">
            <source src="media/{mode}.mp4" type="video/mp4">
            <a href="media/{mode}.mp4">Spill av {escape(title)}</a>
          </video>
          <figcaption><{heading} id="{dom_id}">{escape(title)}</{heading}>{note}</figcaption>
        </figure>'''


def main():
    subprocess.run(['cargo', 'build', '--locked', '--release', '--example', BINARY.name],
                   cwd=ROOT, check=True)
    media = OUT / 'media'
    media.mkdir(parents=True, exist_ok=True)
    modes = {**MODES, 'dark': 'Natt uten måne', 'wind': 'Sterk vind'}
    for mode in modes:
        rust_scene(mode)
    for mode in ('bryggene', 'tjern'):
        prototype_scene(mode)
    scenes = [figure('fjord-scene', 'clear', 'Fjord', 'Rust-motor · <a href="#fjordvaer">Se alle værvariantene</a>'),
              figure('bryggene-scene', 'bryggene', 'Bryggene', 'Python-prototype · Skumring'),
              figure('tjern-scene', 'tjern', 'Tjern', 'Python-prototype · Månenatt')]
    weather = [figure(f'weather-{mode}', mode, title, weather=True) for mode, title in modes.items()]
    page = (WEB / 'index.html').read_text(encoding='utf-8')
    page = page.replace('{{scenes}}', '\n        '.join(scenes)).replace('{{weather}}', '\n        '.join(weather))
    (OUT / 'index.html').write_text(page, encoding='utf-8')
    for name in ('gallery.css', 'gallery.js'):
        shutil.copyfile(WEB / name, OUT / name)
    print(f'Gallery: {OUT / "index.html"}')


if __name__ == '__main__':
    main()
