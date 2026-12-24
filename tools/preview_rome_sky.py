#!/usr/bin/env python3
"""Show the renderer's geometric sun and moon paths for a clear day in Rome."""
import argparse
from datetime import date, datetime, time, timedelta
from pathlib import Path
import subprocess
from zoneinfo import ZoneInfo

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / 'target/release/examples/dump_sky_day'
OUT = ROOT / 'target/demo'
SIZE = 256, 190
BYTES = SIZE[0] * SIZE[1] * 4
ROME = 41.9028, 12.4964
ZONE = ZoneInfo('Europe/Rome')
START, END, STEP = 6 * 60 + 30, 18 * 60, 5
SUN, MOON = '#ffb576', '#adcaee'
TEXT, MUTED, BG = '#f0ecdd', '#b7c1d2', '#111b2b'


def font(size):
    return ImageFont.truetype('DejaVuSans.ttf', size)


def clock(minute):
    h, m = divmod(round(minute), 60)
    return f'{h:02d}:{m:02d}'


def latitude_frames(day):
    minutes = list(range(START, END + 1, STEP))
    midnight = datetime.combine(day, time.min, ZONE)
    times = [str(int((midnight + timedelta(minutes=i)).timestamp())) for i in minutes]
    result = subprocess.run([BINARY, *map(str, ROME), *times], check=True, capture_output=True)
    raw = result.stdout
    assert len(raw) == len(minutes) * BYTES
    angles = [tuple(map(float, line.split(',')[1:3])) for line in result.stderr.decode().splitlines()]
    assert len(angles) == len(minutes)
    return [(minute, *angle, Image.frombytes('RGBA', SIZE, raw[i * BYTES:(i + 1) * BYTES]).convert('RGB'))
            for i, (minute, angle) in enumerate(zip(minutes, angles))]


def transitions(frames):
    # At standard sunrise/sunset the geometric centre is roughly 0.83° below the horizon.
    threshold = -0.833
    crossings = []
    for a, b in zip(frames, frames[1:]):
        if (a[1] - threshold) * (b[1] - threshold) < 0:
            crossings.append(a[0] + STEP * (threshold - a[1]) / (b[1] - a[1]))
    peak = max(frames, key=lambda f: f[1])
    return crossings, peak


def overview(frames, day):
    w, h = SIZE
    sheet = Image.new('RGB', (4 * w, 546), BG)
    pen = ImageDraw.Draw(sheet)
    pen.text((18, 11), f'Roma · {day:%d.%m.%Y}', fill=TEXT, font=font(26))
    pen.text((18, 49), 'Klar himmel, beregnet for lokal tid. Ikke et værvarsel.', fill=MUTED, font=font(14))
    by_time = {row[0]: row for row in frames}
    for i, minute in enumerate((8 * 60, 9 * 60, 12 * 60 + 10, 16 * 60 + 30)):
        _, sun, moon, im = by_time[minute]
        x = i * w
        sheet.paste(im, (x, 76))
        pen.text((x + 12, 273), clock(minute), fill=TEXT, font=font(16))
        pen.text((x + 12, 295), f'Sol {sun:+.0f}°   Måne {moon:+.0f}°', fill=MUTED, font=font(13))

    left, right, top, bottom = 56, 1003, 347, 477
    low, high = -14, 29
    x = lambda t: left + (t - START) * (right - left) / (END - START)
    y = lambda degrees: bottom - (degrees - low) * (bottom - top) / (high - low)
    pen.text((18, 325), 'Høyde over horisonten', fill=TEXT, font=font(15))
    for alt in (-10, 0, 10, 20):
        pen.line((left, y(alt), right, y(alt)), fill='#708196' if alt == 0 else '#28374a')
        pen.text((15, y(alt) - 8), f'{alt}°', fill=MUTED, font=font(12))
    for t in range(7 * 60, END + 1, 60):
        pen.line((x(t), bottom, x(t), bottom + 5), fill='#708196')
        pen.text((x(t) - 15, bottom + 8), clock(t), fill=MUTED, font=font(12))
    for column, ink in [(1, SUN), (2, MOON)]:
        for a, b in zip(frames, frames[1:]):
            if min(a[column], b[column]) >= low:
                pen.line((x(a[0]), y(a[column]), x(b[0]), y(b[column])), fill=ink, width=3)
    for x0, label, color in [(20, 'Sol', SUN), (94, 'Måne', MOON)]:
        pen.line((x0, 525, x0 + 18, 525), fill=color, width=3)
        pen.text((x0 + 24, 516), label, fill=TEXT, font=font(13))
    crossings, peak = transitions(frames)
    summary = f'Høyest kl. {clock(peak[0])} · {peak[1]:.0f}°'
    if len(crossings) == 2:
        summary = f'Ca. {clock(crossings[0])} opp · {summary} · {clock(crossings[1])} ned'
    pen.text((1005, 516), summary, anchor='ra', fill=MUTED, font=font(13))
    sheet.save(OUT / 'roma-solgang.png')


def animate(frames, day):
    images = []
    text_font = font(14)
    for minute, sun, moon, im in frames:
        frame = Image.new('RGB', (512, 421), BG)
        frame.paste(im.resize((512, 380), Image.Resampling.NEAREST), (0, 0))
        pen = ImageDraw.Draw(frame)
        pen.text((12, 395), f'Roma {day:%d.%m.}  {clock(minute)}', fill=TEXT, font=text_font)
        pen.text((500, 395), f'Sol {sun:+.0f}°   Måne {moon:+.0f}°', anchor='ra', fill=MUTED, font=text_font)
        images.append(frame)
    images[0].save(OUT / 'roma-solgang.gif', save_all=True, append_images=images[1:], duration=80, loop=0, optimize=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('day', type=date.fromisoformat, help='local date in Rome (YYYY-MM-DD)')
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    frames = latitude_frames(args.day)
    overview(frames, args.day)
    animate(frames, args.day)
    crossings, peak = transitions(frames)
    print('Rome:', ', '.join(map(clock, crossings)), f'peak {clock(peak[0])} at {peak[1]:.1f}°')
