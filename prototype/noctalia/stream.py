"""One Noctalia pixel-stream v1 producer per open panel (Linux)."""
import array
import fcntl
import math
import mmap
import os
from pathlib import Path
import socket
import struct
import sys
import time

from PIL import Image
from landscapes import bryggene, fjord, tjern, SIZE

HELLO = struct.pack('<II', 1, 1)
REQUEST = struct.pack('<II', 2, 0)
FRAME = struct.pack('<II', 2, 0)
DISPLAY = tuple(n * 2 for n in SIZE)
PERIOD = 0.12


def stream(client, draw):
    client.settimeout(5)
    if client.recv(9) != HELLO:
        return
    fd = os.memfd_create('pixel-weather', os.MFD_CLOEXEC | os.MFD_ALLOW_SEALING)
    try:
        size = DISPLAY[0] * DISPLAY[1] * 4
        os.ftruncate(fd, size)
        fcntl.fcntl(fd, fcntl.F_ADD_SEALS, fcntl.F_SEAL_SHRINK)
        with mmap.mmap(fd, size) as pixels:
            client.sendmsg([struct.pack('<IIII', 1, 0, *DISPLAY)],
                           [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array('i', [fd]))])
            start = deadline = time.monotonic()
            # REQUEST releases the previous frame. Only then may we reuse buffer 0.
            while client.recv(9) == REQUEST:
                time.sleep(max(0, deadline - time.monotonic()))
                now = time.monotonic()
                deadline = max(deadline + PERIOD, now)
                image = draw(math.tau * ((now - start) % 9.6) / 9.6)
                pixels[:] = image.resize(DISPLAY, Image.Resampling.NEAREST).convert('RGBA').tobytes()
                client.sendall(FRAME)
    finally:
        os.close(fd)


def serve(path, draw):
    with socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET) as server:
        server.bind(str(path))
        try:
            server.listen(1)
            server.settimeout(5)
            client, _ = server.accept()
            with client:
                stream(client, draw)
        except (TimeoutError, BrokenPipeError, ConnectionResetError):
            pass  # Panel closed, or never connected.
        finally:
            path.unlink(missing_ok=True)


if __name__ == '__main__':
    serve(Path(sys.argv[1]), {'fjord': fjord, 'bryggene': bryggene, 'tjern': tjern}[sys.argv[2]])
