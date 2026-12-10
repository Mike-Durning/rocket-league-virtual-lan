"""Check production and review browser bundles, then start the normal host without developer tools."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

from paired_host import PairedHost


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def inspect(normal, development):
    base = {"rl_desktop.js", "rl_desktop_bg.wasm", "companion-entry.js"}
    probes = {"benchmark.mjs", "input-latency.mjs"}
    for bundle, expected in ((normal, base), (development, base | probes)):
        files = {p.relative_to(bundle).as_posix() for p in bundle.rglob("*") if p.is_file()}
        assert files == expected, (bundle, files ^ expected)
    for name in ("rl_desktop.js", "rl_desktop_bg.wasm"):
        release = (normal / name).read_bytes()
        review = (development / name).read_bytes()
        for marker in (b"configure_benchmark", b"take_frame_times", b"request_frame"):
            assert marker not in release and marker in review, (name, marker)
    sample = b"Sample map library"
    assert sample not in (normal / "rl_desktop_bg.wasm").read_bytes()
    assert sample in (development / "rl_desktop_bg.wasm").read_bytes()
    return {name: digest(normal / name) for name in sorted(base)}


def native_start(client, profile, runtime):
    from native_window import NativeWindow
    from on_demand_contract import wait_for
    from private_desktop import PrivateDesktop
    exe = client / "rl-desktop.exe"
    with PrivateDesktop() as desktop:
        shell = desktop.launch_shell([exe, "--profile", profile], env=runtime, cwd=client)
        try:
            title = "RL LAN Companion — " + profile.name
            window = NativeWindow(wait_for(lambda: desktop.visible_window(title), seconds=45))
            return {"shell_pid": shell, "graphics_pid": window.pid, "window_title": title}
        finally:
            desktop.run_command([exe, "--profile", profile, "--exit-shell"])
            assert desktop.wait_shell(15000), "Normal desktop failed to exit"


def launch(binaries, normal, directory, native):
    suffix = ".exe" if os.name == "nt" else ""
    client, assets, profile = directory / "client", directory / "assets", directory / "profile"
    client.mkdir()
    shutil.copytree(normal, assets)
    for name in ("rl-cli", "rl-engine", "rl-preview"):
        shutil.copy2(binaries / (name + suffix), client)
    if native:
        shutil.copy2(binaries / "rl-desktop.exe", client)
    markers = ("rllan.smoke.observations", "data-smoke-targets", "native_appearance.ps1",
               "Browser performance measurements", "Navigation timing samples", "Sample map library")
    for executable in client.iterdir():
        image = executable.read_bytes()
        for marker in markers:
            assert all(marker.encode(encoding) not in image for encoding in ("utf8", "utf-16le")), (executable.name, marker)
    # The host and engine see only their shipped siblings and the operating system.
    runtime = {k: v for k, v in os.environ.items() if k.upper() in {
        "SYSTEMROOT", "WINDIR", "LOCALAPPDATA", "APPDATA", "USERPROFILE", "HOME", "TMP", "TEMP", "LANG"}}
    runtime["PATH"] = str(client)
    host = PairedHost(client, profile, assets, directory)
    cli = [client / ("rl-cli" + suffix), "--profile", profile]

    def call(operation):
        return json.loads(subprocess.check_output([*cli, operation], env=runtime, cwd=client, timeout=25))

    try:
        host.start(env=runtime, cwd=client)
        assert call("status") == {"running": False}
        code, _, html = host.request("GET", "/")
        assert code == 200 and b"/pkg/companion-entry.js" in html
        for name in ("companion-entry.js", "rl_desktop.js", "rl_desktop_bg.wasm"):
            code, _, body = host.request("GET", "/pkg/" + name)
            assert code == 200 and body == (assets / name).read_bytes(), name
        for route in ("/web/benchmark.mjs", "/web/input-latency.mjs", "/pkg/benchmark.mjs",
                      "/pkg/input-latency.mjs", "/pkg/codex-smoke.mjs", "/api/smoke"):
            assert host.request("GET", route)[0] == 404, route
        for name in ("review.mjs", "transport.mjs", "thumbnail.mjs", "preview.css"):
            code, _, body = host.request("GET", "/web/" + name)
            assert code == 200 and body, name
        # Raw wasm-bindgen directories from earlier versions still get the paired entry.
        (assets / "companion-entry.js").unlink()
        code, _, fallback = host.request("GET", "/pkg/companion-entry.js")
        assert code == 200 and fallback == (normal / "companion-entry.js").read_bytes()
        started = call("start")
        assert host.submit("status")["Ok"]["pid"] == started["pid"]
        assert host.submit("snapshot")["Ok"]["maps"] == []
        return {"engine_pid": started["pid"], "api_version": started["api_version"],
                "native_window": native_start(client, profile, runtime) if native else None,
                "normal_routes": "served", "developer_routes": "404", "legacy_entry": "matched",
                "runtime_files": sorted(p.name for p in client.iterdir()),
                "child_path": runtime["PATH"]}
    finally:
        try:
            if call("status").get("running"):
                call("shutdown")
                deadline = time.monotonic() + 15
                while call("status").get("running"):
                    assert time.monotonic() < deadline, "Engine failed to exit"
                    time.sleep(.05)
        finally:
            host.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("bin", "normal", "development", "report"):
        parser.add_argument("--" + flag, type=Path, required=True)
    parser.add_argument("--native", action="store_true", help="Also launch the normal Windows desktop")
    args = parser.parse_args()
    normal, development = args.normal.resolve(), args.development.resolve()
    hashes = inspect(normal, development)
    with tempfile.TemporaryDirectory(prefix="rl-normal-client-") as tmp:
        result = launch(args.bin.resolve(), normal, Path(tmp), args.native)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps({"normal_files": hashes, "startup": result}, indent=2) + "\n",
                           encoding="utf8")
    print("PASS normal client and engine startup, release bundle contents, developer routes and legacy entry")
