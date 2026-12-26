#!/usr/bin/env python3
"""Generate 1x/2x stills, weather contact sheets, and 2x looping GIFs for motif review."""
import argparse
from pathlib import Path
import subprocess

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / 'target/release/examples/dump_motif_weather'
OUT = ROOT / 'target/review'
SIZE = 256, 190
BYTES = SIZE[0] * SIZE[1] * 4

SHEET_MODES = [
    ('reference', 'Referanse'),
    ('clear', 'Klar dag'),
    ('sunrise', 'Soloppgang'),
    ('sunset', 'Solnedgang'),
    ('blue-hour', 'Blåtimen'),
    ('night', 'Månenatt'),
    ('cloudy', 'Overskyet'),
    ('fog', 'Tåke'),
    ('rain', 'Regn'),
    ('storm', 'Tordenvær'),
    ('sleet', 'Sludd'),
    ('snow', 'Snø'),
    ('frozen', 'Frossen (dag)'),
    ('frozen-night', 'Frossen (natt)'),
    ('christmas', 'Jul (natt)'),
    ('frozen-christmas', 'Jul + is + snø'),
]

GIF_MODES = [
    'reference', 'clear', 'sunset', 'night', 'rain', 'rain-night', 'snow',
    'frozen', 'frozen-night', 'christmas', 'frozen-christmas',
]


def render_frames(motif, mode, count, hud=False):
    command = [BINARY, motif, mode, str(count)]
    if hud:
        command.append('--hud')
    raw = subprocess.check_output(command)
    assert len(raw) == BYTES * count
    return [Image.frombytes('RGBA', SIZE, raw[i:i + BYTES]).convert('RGB')
            for i in range(0, len(raw), BYTES)]


def write_sheet(motif, dest, hud):
    w, h = SIZE
    caption = 24
    sheet = Image.new('RGB', (4 * w, 4 * (h + caption)), '#111a2b')
    pen = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype('DejaVuSans.ttf', 13)
    except OSError:
        font = ImageFont.load_default()
    for i, (mode, label) in enumerate(SHEET_MODES):
        x, y = (i % 4) * w, (i // 4) * (h + caption)
        img = render_frames(motif, mode, 1, hud=hud)[0]
        palette = img.getcolors(maxcolors=32)
        assert palette is not None, f'{motif}/{mode} exceeded 32 colors'
        colors = len(palette)
        sheet.paste(img, (x, y))
        pen.text((x + 8, y + h + 4), f'{label} ({colors} farger)', fill='#e9e5d5', font=font)
    suffix = '-hud' if hud else ''
    sheet.save(dest / f'{motif}-sheet{suffix}.png')


def build_motif(motif):
    dest = OUT / motif
    dest.mkdir(parents=True, exist_ok=True)
    # 1x native and 2x nearest-neighbour reference and frozen stills.
    ref = render_frames(motif, 'reference', 1)[0]
    ref.save(dest / f'{motif}-1x.png')
    ref.resize((512, 380), Image.Resampling.NEAREST).save(dest / f'{motif}-2x.png')
    frozen = render_frames(motif, 'frozen', 1)[0]
    frozen.save(dest / f'{motif}-frozen-1x.png')
    frozen.resize((512, 380), Image.Resampling.NEAREST).save(dest / f'{motif}-frozen-2x.png')
    xmas = render_frames(motif, 'frozen-christmas', 1)[0]
    xmas.save(dest / f'{motif}-christmas-1x.png')
    xmas.resize((512, 380), Image.Resampling.NEAREST).save(dest / f'{motif}-christmas-2x.png')

    for hud in (False, True):
        write_sheet(motif, dest, hud)

    # Seamless 2x nearest-neighbour animated GIF loops.
    count = 80
    durations = [10 * (round((i + 1) * 960 / count) - round(i * 960 / count)) for i in range(count)]
    for mode in GIF_MODES:
        frames = [im.resize((512, 380), Image.Resampling.NEAREST)
                  for im in render_frames(motif, mode, count)]
        frames[0].save(
            dest / f'{motif}-{mode}.gif',
            save_all=True,
            append_images=frames[1:],
            duration=durations,
            loop=0,
            optimize=True,
        )


def write_index(motifs):
    cards = []
    for motif in motifs:
        title = motif.replace('_', ' ').title()
        gifs = '\n'.join(
            f'<figure><img src="{motif}/{motif}-{m}.gif" width="512" height="380" alt="{title} {m}">'
            f'<figcaption>{title} · {m} (2× loop)</figcaption></figure>'
            for m in GIF_MODES
        )
        cards.append(f'''
<section>
  <h2>{title}</h2>
  <div class="row">
    <figure><img src="{motif}/{motif}-1x.png" width="256" height="190" alt="{title} 1x"><figcaption>1× native (256×190)</figcaption></figure>
    <figure><img src="{motif}/{motif}-2x.png" width="512" height="380" alt="{title} 2x"><figcaption>2× nearest-neighbour (512×380)</figcaption></figure>
  </div>
  <figure><img src="{motif}/{motif}-sheet.png" alt="{title} kontaktark"><figcaption>{title} · 16 lys-/vær-/sesongtilstander</figcaption></figure>
  <figure><img src="{motif}/{motif}-sheet-hud.png" alt="{title} kontaktark med HUD"><figcaption>{title} · Med HUD</figcaption></figure>
  <div class="grid">{gifs}</div>
</section>''')
    html = f'''<!doctype html>
<html lang="nb"><head><meta charset="utf-8"><title>Pixel Weather · Motiv-review</title>
<style>
  body {{ background:#0d1422; color:#e9e5d5; font-family:system-ui,sans-serif; margin:24px; }}
  img {{ image-rendering:pixelated; border:1px solid #2b3850; display:block; max-width:100%; height:auto; }}
  .row,.grid {{ display:flex; flex-wrap:wrap; gap:16px; margin:16px 0; }}
  figure {{ margin:0; }} figcaption {{ font-size:13px; color:#b8c2d4; margin-top:6px; }}
</style></head><body><h1>Pixel Weather · Forhåndsvisning før build</h1>{''.join(cards)}</body></html>'''
    (OUT / 'index.html').write_text(html, encoding='utf-8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('motifs', nargs='*', default=['fjord', 'tjern', 'bryggene', 'munkegata', 'new_york'])
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    for m in args.motifs:
        build_motif(m)
    write_index(args.motifs)
    print(f'Review previews written to {OUT}/index.html')
