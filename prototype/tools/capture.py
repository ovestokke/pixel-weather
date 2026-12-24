#!/usr/bin/env python3
"""Export deterministic PNG/GIF/MP4 previews from the real Canvas renderer.

Requires Chromium, ffmpeg, Pillow and the Python websockets package. It starts
its own loopback-only static server and a temporary headless Chromium profile.
No live weather requests, Noctalia commands or system configuration are used.
"""
from __future__ import annotations

import argparse
import asyncio
import base64
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time
import urllib.request

from PIL import Image
import websockets

ROOT = Path(__file__).resolve().parents[1]
SCENARIOS = ("sun", "day-rain", "dusk", "night")


class QuietHandler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(ROOT), **kwargs)

    def log_message(self, *_args):
        pass


class Cdp:
    def __init__(self, ws):
        self.ws = ws
        self.next_id = 0

    async def call(self, method, **params):
        self.next_id += 1
        call_id = self.next_id
        await self.ws.send(json.dumps({"id": call_id, "method": method, "params": params}))
        while True:
            message = json.loads(await self.ws.recv())
            if message.get("id") == call_id:
                if "error" in message:
                    raise RuntimeError(f"{method}: {message['error']}")
                return message.get("result", {})

    async def evaluate(self, expression):
        result = await self.call("Runtime.evaluate", expression=expression, returnByValue=True)
        if "exceptionDetails" in result:
            raise RuntimeError(result["exceptionDetails"].get("text", "JavaScript evaluation failed"))
        return result.get("result", {}).get("value")


async def capture() -> None:
    server = ThreadingHTTPServer(("127.0.0.1", 0), QuietHandler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    chromium = shutil.which("chromium") or shutil.which("chromium-browser") or shutil.which("google-chrome")
    if not chromium:
        raise RuntimeError("Chromium is required for preview export")
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("ffmpeg is required for GIF/MP4 export")

    with tempfile.TemporaryDirectory(prefix="pixel-weather-export-") as temporary:
        temp = Path(temporary)
        profile = temp / "profile"
        process = subprocess.Popen([
            chromium, "--headless", "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage",
            "--hide-scrollbars", "--remote-debugging-port=0", f"--user-data-dir={profile}", "about:blank",
        ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            port_file = profile / "DevToolsActivePort"
            for _ in range(100):
                if port_file.exists():
                    break
                if process.poll() is not None:
                    raise RuntimeError("Headless Chromium exited before opening DevTools")
                time.sleep(.05)
            port = int(port_file.read_text().splitlines()[0])
            pages = json.load(urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list"))
            ws_url = next(page["webSocketDebuggerUrl"] for page in pages if page["type"] == "page")
            async with websockets.connect(ws_url, max_size=32 * 1024 * 1024) as ws:
                cdp = Cdp(ws)
                await cdp.call("Page.enable")
                await cdp.call("Emulation.setDeviceMetricsOverride", width=768, height=768, deviceScaleFactor=1, mobile=False)
                url = f"http://127.0.0.1:{server.server_port}/index.html?capture=1"
                await cdp.call("Page.navigate", url=url)
                for _ in range(100):
                    if await cdp.evaluate("Boolean(window.pixelWeather)"):
                        break
                    await asyncio.sleep(.05)
                else:
                    raise RuntimeError("Prototype did not initialize")

                previews = ROOT / "previews"
                previews.mkdir(exist_ok=True)
                for scenario in SCENARIOS:
                    await cdp.evaluate(f"window.pixelWeather.setScenario({json.dumps(scenario)}); window.pixelWeather.renderFrame(0)")
                    shot = await cdp.call("Page.captureScreenshot", format="png", fromSurface=True, captureBeyondViewport=False)
                    (previews / f"{scenario}.png").write_bytes(base64.b64decode(shot["data"]))

                frame_dir = temp / "frames"
                frame_dir.mkdir()
                output_frame = 0
                for scenario in SCENARIOS:
                    await cdp.evaluate(f"window.pixelWeather.setScenario({json.dumps(scenario)})")
                    for animation_frame in range(16):
                        await cdp.evaluate(f"window.pixelWeather.renderFrame({animation_frame})")
                        shot = await cdp.call("Page.captureScreenshot", format="png", fromSurface=True, captureBeyondViewport=False)
                        (frame_dir / f"{output_frame:04d}.png").write_bytes(base64.b64decode(shot["data"]))
                        output_frame += 1

                # Native-art-resolution contact sheet: four 256px panels, no fractional resampling.
                sheet = Image.new("RGB", (512, 512))
                for index, scenario in enumerate(SCENARIOS):
                    with Image.open(previews / f"{scenario}.png") as image:
                        panel = image.resize((256, 256), Image.Resampling.NEAREST)
                        sheet.paste(panel, ((index % 2) * 256, (index // 2) * 256))
                sheet.save(previews / "overview.png")

            subprocess.run([
                ffmpeg, "-hide_banner", "-loglevel", "error", "-y", "-framerate", "8", "-i", str(frame_dir / "%04d.png"),
                "-filter_complex", "split[a][b];[a]palettegen=max_colors=128[p];[b][p]paletteuse=dither=none",
                "-loop", "0", str(previews / "pixel-weather.gif"),
            ], check=True)
            subprocess.run([
                ffmpeg, "-hide_banner", "-loglevel", "error", "-y", "-framerate", "8", "-i", str(frame_dir / "%04d.png"),
                "-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p", "-movflags", "+faststart",
                str(previews / "pixel-weather.mp4"),
            ], check=True)
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
            server.shutdown()
    print(f"Wrote {len(SCENARIOS)} PNGs, overview.png, pixel-weather.gif and pixel-weather.mp4 to {ROOT / 'previews'}")


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    asyncio.run(capture())
