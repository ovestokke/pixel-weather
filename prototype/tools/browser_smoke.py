#!/usr/bin/env python3
"""Browser smoke test for immediate drag feedback and animation lifecycle."""
import asyncio
import base64
from http.server import ThreadingHTTPServer
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time
import urllib.request

import websockets
from capture import Cdp, QuietHandler

ROOT = Path(__file__).resolve().parents[1]


async def run() -> None:
    server = ThreadingHTTPServer(("127.0.0.1", 0), QuietHandler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    chromium = shutil.which("chromium") or shutil.which("chromium-browser") or shutil.which("google-chrome")
    with tempfile.TemporaryDirectory(prefix="pixel-weather-smoke-") as temporary:
        profile = Path(temporary) / "profile"
        process = subprocess.Popen([
            chromium, "--headless", "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage",
            "--hide-scrollbars", "--remote-debugging-port=0", f"--user-data-dir={profile}", "about:blank",
        ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            port_file = profile / "DevToolsActivePort"
            for _ in range(100):
                if port_file.exists():
                    break
                time.sleep(.05)
            port = int(port_file.read_text().splitlines()[0])
            pages = json.load(urllib.request.urlopen(f"http://127.0.0.1:{port}/json/list"))
            ws_url = next(page["webSocketDebuggerUrl"] for page in pages if page["type"] == "page")
            async with websockets.connect(ws_url, max_size=32 * 1024 * 1024) as ws:
                cdp = Cdp(ws)
                await cdp.call("Page.enable")
                await cdp.call("Emulation.setDeviceMetricsOverride", width=1000, height=1250, deviceScaleFactor=1, mobile=False)
                await cdp.call("Page.navigate", url=f"http://127.0.0.1:{server.server_port}/index.html")
                for _ in range(100):
                    if await cdp.evaluate("Boolean(window.pixelWeather)"):
                        break
                    await asyncio.sleep(.05)
                await cdp.evaluate("window.pixelWeather.setScenario('day-rain')")
                await asyncio.sleep(.15)
                initial = await cdp.evaluate("window.pixelWeather.getState()")
                assert initial["running"], initial
                assert initial["scale"] == 3, initial

                rect = await cdp.evaluate("JSON.stringify(document.querySelector('#weather-canvas').getBoundingClientRect().toJSON())")
                rect = json.loads(rect)
                x = rect["x"] + (26 + (18.5 / 24) * 216) / 256 * rect["width"]
                y = rect["y"] + 225 / 256 * rect["height"]
                await cdp.call("Input.dispatchMouseEvent", type="mouseMoved", x=rect["x"] + rect["width"] / 2, y=rect["y"] + 100 / 256 * rect["height"])
                scene_cursor = await cdp.evaluate("document.querySelector('#weather-canvas').style.cursor")
                assert scene_cursor == "default", scene_cursor
                await cdp.call("Input.dispatchMouseEvent", type="mouseMoved", x=x, y=y)
                graph_cursor = await cdp.evaluate("document.querySelector('#weather-canvas').style.cursor")
                assert graph_cursor == "ew-resize", graph_cursor
                print("PASS resize cursor appears only over the graph")
                await cdp.call("Input.dispatchMouseEvent", type="mousePressed", x=x, y=y, button="left", clickCount=1)
                await cdp.call("Input.dispatchMouseEvent", type="mouseMoved", x=x + 2, y=y, button="left", buttons=1)
                during = await cdp.evaluate("window.pixelWeather.getState()")
                assert during["selected"] == 18, during
                await cdp.call("Input.dispatchMouseEvent", type="mouseReleased", x=x + 2, y=y, button="left", clickCount=1)
                await asyncio.sleep(.35)
                after = await cdp.evaluate("window.pixelWeather.getState()")
                assert after["selected"] == 18, after
                assert after["running"] and after["frame"] > initial["frame"], after
                print("PASS drag selects the hour before release; animation continues after release")

                await cdp.evaluate("window.pixelWeather.setOpen(false)")
                closed = await cdp.evaluate("window.pixelWeather.getState()")
                assert not closed["running"] and not closed["isOpen"], closed
                closed_frame = closed["frame"]
                await asyncio.sleep(.2)
                assert (await cdp.evaluate("window.pixelWeather.getState()"))["frame"] == closed_frame
                print("PASS closing the card cancels animation and freezes the frame counter")

                await cdp.evaluate("window.pixelWeather.setOpen(true)")
                await asyncio.sleep(.15)
                assert (await cdp.evaluate("window.pixelWeather.getState()"))["running"]
                await cdp.call("Input.dispatchKeyEvent", type="keyDown", key="Home", code="Home", windowsVirtualKeyCode=36)
                await cdp.call("Input.dispatchKeyEvent", type="keyUp", key="Home", code="Home", windowsVirtualKeyCode=36)
                assert (await cdp.evaluate("window.pixelWeather.getState()"))["selected"] == 0
                print("PASS reopening resumes animation; Home selects hour 00")

                colors = await cdp.evaluate("window.pixelWeather.getCanvasColors()")
                assert len(colors) <= 32, len(colors)
                assert all(color.endswith(",255") for color in colors)
                print(f"PASS live canvas uses {len(colors)} opaque colours")

                shot = await cdp.call("Page.captureScreenshot", format="png", fromSurface=True, captureBeyondViewport=False)
                out_dir = Path("/tmp/pixel-weather-review")
                out_dir.mkdir(parents=True, exist_ok=True)
                (out_dir / "interactive.png").write_bytes(base64.b64decode(shot["data"]))
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
            server.shutdown()


if __name__ == "__main__":
    asyncio.run(run())
