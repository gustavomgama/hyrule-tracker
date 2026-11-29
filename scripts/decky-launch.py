import asyncio
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile
import types
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
BUNDLE = REPO / "dist"
BINARY = REPO / "target" / "debug" / "htbridge.exe"
sys.dont_write_bytecode = True


def fail(message):
    print(f"fail {message}")
    raise SystemExit(1)


def junction(link, target):
    made = subprocess.run(
        ["cmd", "/c", "mklink", "/J", str(link), str(target)],
        capture_output=True,
        text=True,
    )
    if made.returncode != 0:
        fail(f"junction {link}: {made.stderr.strip() or made.stdout.strip()}")


def unlink(link):
    try:
        os.rmdir(link)
    except OSError:
        shutil.rmtree(link, ignore_errors=True)


def load_plugin(plugin_dir, runtime, logs, home):
    stub = types.ModuleType("decky")
    stub.DECKY_PLUGIN_DIR = str(plugin_dir)
    stub.DECKY_PLUGIN_RUNTIME_DIR = str(runtime)
    stub.DECKY_PLUGIN_LOG_DIR = str(logs)
    stub.DECKY_USER_HOME = str(home)
    sys.modules["decky"] = stub
    spec = importlib.util.spec_from_file_location("decky_main", REPO / "decky" / "main.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.Plugin()


def fetch(url, body=None):
    request = urllib.request.Request(url, data=body)
    if body is not None:
        request.add_header("Content-Type", "application/json")
    with urllib.request.urlopen(request, timeout=15) as answer:
        return answer.status, answer.read()


async def check(plugin, url):
    status, page = await asyncio.to_thread(fetch, url)
    if status != 200 or b"<script" not in page:
        fail(f"page {status} {len(page)} bytes")
    print(f"ok page {status} {len(page)} bytes")

    base = url.split("?", 1)[0]
    status, body = await asyncio.to_thread(
        fetch, f"{base}api/rpc", json.dumps({"method": "findSaveFolders"}).encode()
    )
    folders = json.loads(body).get("result")
    if status != 200 or not isinstance(folders, list):
        fail(f"findSaveFolders {status} {body[:120]!r}")
    print(f"ok findSaveFolders {status} {len(folders)} folders")

    log = await plugin.get_log()
    if "Tracker listening on port" not in log:
        fail(f"log missing the port line: {log!r}")
    print("ok log names the port")


async def main():
    if not (BUNDLE / "index.html").exists():
        fail("no built UI: run npm run build first")
    if not BINARY.exists():
        fail("no target/debug/htbridge.exe: run cargo build -p app --bin htbridge first")

    work = Path(tempfile.mkdtemp(prefix="hyrule-launch-"))
    plugin_dir = work / "plugin"
    runtime = work / "runtime"
    logs = work / "logs"
    try:
        (plugin_dir / "bin").mkdir(parents=True)
        shutil.copy2(BINARY, plugin_dir / "bin" / "htbridge.exe")
        (plugin_dir / "package.json").write_text(
            json.dumps({"trackerVersion": "2.0.7"}), encoding="utf-8"
        )
        junction(plugin_dir / "ui", BUNDLE)
        junction(plugin_dir / "data", REPO / "data")

        plugin = load_plugin(plugin_dir, runtime, logs, work)
        answer = await plugin.get_tracker()
        url = answer["url"]
        prefix = "http://127.0.0.1:"
        port, _, rest = url[len(prefix) :].partition("/")
        token = rest.split("/", 1)[0]
        if (
            not url.startswith(prefix)
            or not port.isdigit()
            or len(token) != 48
            or rest != f"{token}/?decky=1"
        ):
            fail(f"unexpected url {url}")
        print(f"ok url {url}")

        again = await plugin.get_tracker()
        if again["url"] != url:
            fail(f"second call restarted the server: {again['url']}")
        print("ok second call reuses the server")

        await check(plugin, url)

        await plugin._unload()
        if plugin._url is not None or plugin._process is not None:
            fail("unload kept the process")
        print("ok unload stops the server")

        bare = work / "bare"
        bare.mkdir()
        (bare / "package.json").write_text(json.dumps({"trackerVersion": "2.0.7"}), encoding="utf-8")
        argv = plugin._command(bare, runtime, "2.0.7")
        expected = [str(bare / "bin" / "node"), str(bare / "server.mjs"), str(bare), str(runtime), "2.0.7"]
        if argv != expected:
            fail(f"node fallback {argv}")
        print("ok node fallback without the binary")
    finally:
        unlink(plugin_dir / "ui")
        unlink(plugin_dir / "data")
        shutil.rmtree(work, ignore_errors=True)


try:
    asyncio.run(main())
except SystemExit:
    raise
except Exception as error:
    fail(f"{type(error).__name__}: {error}")
print("every row matches")
