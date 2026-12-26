#!/usr/bin/env python3
"""Exercise pixel-stream v1 on a private socket; optionally measure the producer."""
import argparse
import array
from collections import Counter
from contextlib import contextmanager
import fcntl
import json
import mmap
import os
from pathlib import Path
import re
import resource
import select
import signal
import socket
import stat
import statistics
import struct
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[1]
HELLO = struct.pack('<II', 1, 1)
REQUEST = FRAME = struct.pack('<II', 2, 0)
DISPLAY = 512, 380
SIZE = DISPLAY[0] * DISPLAY[1] * 4


@contextmanager
def producer(command, *options, motif='fjord', env=None):
    with tempfile.TemporaryDirectory(prefix='pixel-weather-') as tmp:
        path = Path(tmp) / 'stream.sock'
        with subprocess.Popen([*command, path, motif, *options], env=env) as process:
            try:
                with socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET) as client:
                    client.settimeout(2)
                    until = time.monotonic() + 3
                    while True:
                        try:
                            client.connect(str(path))
                            break
                        except (FileNotFoundError, ConnectionRefusedError):
                            if process.poll() is not None or time.monotonic() >= until:
                                raise
                            time.sleep(.005)
                    yield client, process.pid
                assert process.wait(timeout=2) == 0, 'producer did not exit cleanly'
                assert not path.exists(), 'producer left its socket behind'
                assert not path.with_suffix('.sock.json').exists(), 'producer left its status behind'
                assert not path.with_suffix('.sock.hour').exists(), 'producer left its hour selection behind'
            finally:
                if process.poll() is None:
                    process.kill()


@contextmanager
def connect_buffer(client, strict_seals=True):
    client.sendall(HELLO)
    width = array.array('i').itemsize
    packet, anc, flags, _ = client.recvmsg(17, socket.CMSG_SPACE(width), socket.MSG_CMSG_CLOEXEC)
    rights = array.array('i')
    for level, kind, data in anc:
        if (level, kind) == (socket.SOL_SOCKET, socket.SCM_RIGHTS):
            rights.frombytes(data[:len(data) // width * width])
    try:
        assert packet == struct.pack('<IIII', 1, 0, *DISPLAY)
        assert flags & (socket.MSG_TRUNC | socket.MSG_CTRUNC) == 0
        fd, = rights
        assert os.fstat(fd).st_size == SIZE
        seals = fcntl.fcntl(fd, fcntl.F_GET_SEALS)
        assert seals & fcntl.F_SEAL_SHRINK
        if strict_seals:
            assert seals & fcntl.F_SEAL_GROW
            assert seals & fcntl.F_SEAL_SEAL
        with mmap.mmap(fd, SIZE, access=mmap.ACCESS_READ) as pixels:
            yield pixels
    finally:
        for fd in rights:
            os.close(fd)


def request(client):
    client.sendall(REQUEST)
    packet, anc, flags, _ = client.recvmsg(9, socket.CMSG_SPACE(array.array('i').itemsize))
    assert packet == FRAME and not anc and not flags


def smoke(command, *options, strict=True):
    from PIL import Image

    with producer(command, *options) as (client, _), connect_buffer(client, strict_seals=strict) as pixels:
        if strict:
            peer = Path(client.getpeername())
            assert stat.S_IMODE(peer.stat().st_mode) == 0o600, 'socket mode is not 0600'
        assert not select.select([client], [], [], .12)[0], 'unsolicited frame before REQUEST'
        request(client)
        first = bytes(pixels)
        image = Image.frombytes('RGBA', DISPLAY, first)
        assert image.getchannel('A').getextrema() == (255, 255)
        native = image.resize((256, 190), Image.Resampling.NEAREST)
        assert image.tobytes() == native.resize(DISPLAY, Image.Resampling.NEAREST).tobytes()
        assert not select.select([client], [], [], .2)[0], 'unsolicited frame after REQUEST'
        assert bytes(pixels) == first, 'buffer changed while the client owned it'
        request(client)
        assert bytes(pixels) != first, 'the fjord did not animate'
    with producer(command, *options) as (client, _):
        client.sendall(HELLO + b'\x00')
        assert client.recv(1) == b'', 'accepted an oversized HELLO'
    with producer(command, *options) as (client, _), connect_buffer(client, strict_seals=strict):
        client.sendall(REQUEST + b'\x00')
        assert client.recv(1) == b'', 'accepted an oversized REQUEST'
    if strict:
        for extra in ('bryggene', 'tjern', 'munkegata', 'new_york'):
            with producer(command, *options, motif=extra) as (client, _), connect_buffer(client) as pixels:
                request(client)
                first = bytes(pixels)
                request(client)
                assert bytes(pixels) != first, f'{extra} did not animate'
    print('Private socket: handshake, sealed buffer, 2× RGBA8, pacing, invalid packets, all motifs and cleanup OK.')


def sigterm_smoke(command):
    with tempfile.TemporaryDirectory(prefix='pixel-weather-sigterm-') as tmp:
        path = Path(tmp) / 'stream.sock'
        with subprocess.Popen([*command, path, 'fjord', '--status', '--offline']) as process:
            try:
                with socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET) as client:
                    client.settimeout(2)
                    until = time.monotonic() + 3
                    while True:
                        try:
                            client.connect(str(path))
                            break
                        except (FileNotFoundError, ConnectionRefusedError):
                            if process.poll() is not None or time.monotonic() >= until:
                                raise
                            time.sleep(.005)
                    with connect_buffer(client):
                        request(client)
                        status_path = Path(f'{path}.json')
                        hour_path = Path(f'{path}.hour')
                        hour_path.write_text('now', encoding='ascii')
                        assert status_path.exists()
                        assert stat.S_IMODE(status_path.stat().st_mode) == 0o600
                        process.send_signal(signal.SIGTERM)
                        assert process.wait(timeout=2) == 0, 'producer did not exit cleanly on SIGTERM'
            finally:
                if process.poll() is None:
                    process.kill()
        assert not path.exists(), 'producer left socket behind after SIGTERM'
        assert not Path(f'{path}.json').exists(), 'producer left status behind after SIGTERM'
        assert not Path(f'{path}.hour').exists(), 'producer left hour selection behind after SIGTERM'
    print('SIGTERM cleanup: socket, status, and hour selection removed cleanly.')


def status_smoke(command):
    with tempfile.TemporaryDirectory(prefix='pixel-weather-test-cache-') as cache:
        # If mode isolation regresses, this invalid UA must fail before any request.
        env = dict(os.environ, XDG_CACHE_HOME=cache, PIXEL_WEATHER_MET_USER_AGENT='invalid')
        for mode, state in [('offline', 'disabled'), ('fixture', 'fixture')]:
            with producer(command, '--status', f'--{mode}', '--lat', '69.64929',
                          '--lon', '18.95539', '--place-label', 'Tromsø', env=env
                          ) as (client, _), connect_buffer(client) as pixels:
                path = Path(f'{client.getpeername()}.json')
                assert not path.exists(), 'status appeared before the first REQUEST'
                request(client)
                status = json.loads(path.read_bytes())
                assert (status['version'], status['scene_id'], status['source'], status['state']) == (
                    1, 'fjord', mode, state)
                assert (status['latitude'], status['longitude']) == (69.6492, 18.9553)
                assert status['selected_at_unix'] is None
                theme = status['theme']
                assert set(theme) == {'surface', 'raised', 'foreground', 'muted', 'temperature',
                                      'precipitation', 'selection', 'divider'}
                assert all(re.fullmatch(r'#[0-9A-F]{6}', color) for color in theme.values())
                if mode == 'offline':
                    assert status['weather'] is None and status['hourly'] == [] and status['daily_samples'] == []
                else:
                    assert status['weather']['symbol_code'] == 'rain'
                    assert status['weather']['precipitation_mm_per_hour'] > 0
                    assert status['weather']['wind_from_deg'] == 245
                    hourly = status['hourly']
                    assert len(hourly) == 25 and hourly[0] == status['weather']
                    assert len({hour['temperature_c'] for hour in hourly}) > 5
                    assert len({hour['wind_from_deg'] for hour in hourly}) == 25
                    days = status['daily_samples']
                    dates = [point['forecast_at_unix'] for point in days]
                    assert dates == sorted(set(dates))
                    assert dates[-1] - dates[0] >= 7 * 24 * 3600
                    assert dates[len(hourly) - 1] == hourly[-1]['forecast_at_unix']
                    assert len({point['symbol_code'] for point in days[len(hourly):]}) >= 6
                    initial = sky_color(pixels)
                    control = path.with_suffix('.hour')
                    at = hourly[10]['forecast_at_unix']
                    control.write_text(str(at), encoding='ascii')
                    preview = select_on_next_frame(client, path, at)
                    assert preview['weather'] == status['weather'], 'preview changed the current forecast'
                    assert preview['theme']['surface'] != theme['surface'], 'panel did not follow the preview palette'
                    assert sky_color(pixels) != initial, 'the sky did not follow the preview'
                    control.write_text('now', encoding='ascii')
                    select_on_next_frame(client, path, None)
                    assert max(abs(a - b) for a, b in zip(sky_color(pixels), initial)) <= 2, (
                        'reset did not restore the live sky')
        assert not list(Path(cache).iterdir()), 'an offline mode accessed the forecast cache'
    print('Offline and fixture modes: coordinates, hourly and weekly data, wind direction, preview/reset and cleanup OK.')


def capabilities_and_auto_smoke(command):
    with tempfile.TemporaryDirectory(prefix='pixel-weather-test-cap-') as cache:
        env = dict(os.environ, XDG_CACHE_HOME=cache, PIXEL_WEATHER_MET_USER_AGENT='invalid')
        probe = subprocess.run([*command, '--capabilities'], capture_output=True, text=True, check=True, env=env)
        cap = json.loads(probe.stdout)
        assert cap['auto_scene'] is True
        assert cap['scenes'] == ['fjord', 'bryggene', 'tjern', 'munkegata', 'new_york']
        assert not list(Path(cache).iterdir()), '--capabilities touched the cache'

        cases = [
            ([], 'tjern', (None, None)),
            (['--lat', '37.5665', '--lon', '126.9780'], 'tjern', (37.5665, 126.978)),
            (['--lat', '63.4305', '--lon', '10.3951'], 'munkegata', (63.4305, 10.3951)),
            (['--lat', '59.9139', '--lon', '10.7522'], 'tjern', (59.9139, 10.7522)),
            (['--lat', '59.9139', '--lon', '10.7522', '--country', 'NO'], 'fjord', (59.9139, 10.7522)),
        ]
        for extra, expected_scene, expected_coords in cases:
            with producer(command, '--status', '--offline', *extra, motif='auto', env=env
                          ) as (client, _), connect_buffer(client) as pixels:
                path = Path(f'{client.getpeername()}.json')
                request(client)
                first = bytes(pixels)
                status = json.loads(path.read_bytes())
                assert status['version'] == 1
                assert status['scene_id'] == expected_scene
                assert (status['latitude'], status['longitude']) == expected_coords
                request(client)
                assert bytes(pixels) != first, f'auto ({expected_scene}) did not animate'
        assert not list(Path(cache).iterdir()), 'offline auto mode touched the cache'
    print('Capabilities probe and auto scene selection: JSON probe, no-location default, Seoul, Trondheim, and country OK.')


def sky_color(pixels):
    # Rain may change individual pixels between frames. Compare the base sky ink.
    return Counter(pixels[i:i + 4] for i in range(0, DISPLAY[0] * 4, 4)).most_common(1)[0][0]


def select_on_next_frame(client, path, expected):
    request(client)
    status = json.loads(path.read_bytes())
    assert status['selected_at_unix'] == expected, f'next frame did not select hour {expected!r}'
    return status


def benchmark(command, seconds, *options, strict=True):
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    with producer(command, *options) as (client, pid), connect_buffer(client, strict_seals=strict):
        start = time.monotonic()
        samples = []
        while time.monotonic() - start < seconds:
            tick = time.monotonic()
            request(client)
            samples.append((time.monotonic() - tick) * 1000)
        duration = time.monotonic() - start
        with open(f'/proc/{pid}/smaps_rollup') as stat:
            rss = next(int(line.split()[1]) for line in stat if line.startswith('Rss:'))
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = after.ru_utime - before.ru_utime + after.ru_stime - before.ru_stime
    p95 = statistics.quantiles(samples, n=20, method='inclusive')[18] if len(samples) > 1 else samples[0]
    print(f'{len(samples)} frames / {duration:.2f} s = {len(samples) / duration:.2f} fps; '
          f'{100 * cpu / duration:.3f}% of one CPU; {rss / 1024:.2f} MiB RSS; '
          f'request→frame {statistics.median(samples):.2f} ms median, {p95:.2f} ms p95 (including pacing).')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--seconds', type=float, help='measure for this many seconds instead of smoke testing')
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/release/pixel-weather')
    args = parser.parse_args()
    command = [args.binary.resolve()]
    if args.seconds is None:
        smoke(command, '--offline', '--lat', '37.5665', '--lon', '126.9780', strict=True)
        sigterm_smoke(command)
        status_smoke(command)
        capabilities_and_auto_smoke(command)
    elif args.seconds > 0:
        benchmark(command, args.seconds, '--offline', strict=True)
    else:
        parser.error('--seconds must be positive')
