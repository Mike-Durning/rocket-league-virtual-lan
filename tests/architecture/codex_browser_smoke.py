"""Verify rendered browser input, a persisted change, reload and optional Windows round trip."""
import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

from codex_smoke_events import read_capture, verify_reload
from paired_host import PairedHost


def until(description, read, seconds=12):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if value := read():
            return value
        time.sleep(.05)
    raise TimeoutError(f"Expected {description}")


def exercise(binaries, normal, folder, paired):
    assets, profile = folder / "assets", folder / "SmokeReview"
    shutil.copytree(normal, assets)
    cli = [binaries / ("rl-cli.exe" if os.name == "nt" else "rl-cli"), "--profile", profile]
    host = PairedHost(binaries, profile, assets, folder)

    def call(op):
        return json.loads(subprocess.check_output([*cli, op], timeout=25))

    def persisted(order):
        if host.submit("get_settings")["Ok"]["frontend"]["navigation"] != order:
            return False
        return json.loads((profile / "frontend.json").read_bytes())["navigation"] == order

    try:
        host.start()
        pid = call("start")["pid"]
        original = call("get_settings")["frontend"]["navigation"]
        assert original[:2] == ["play", "maps"], original
        swapped = [original[1], original[0], *original[2:]]
        with ExitStack() as stack:
            shutil.copyfile(Path(__file__).with_name("codex_smoke_entry.js"), assets / "companion-entry.js")
            if paired:
                from native_window import NativeWindow
                from native_window_contract import controls
                from private_desktop import PrivateDesktop
                desktop = stack.enter_context(PrivateDesktop())
                exe = binaries / "rl-desktop.exe"
                desktop.launch_shell([exe, "--profile", profile])

                def close_shell():
                    desktop.run_command([exe, "--profile", profile, "--exit-shell"])
                    assert desktop.wait_shell(15000), "Native smoke shell did not exit"

                stack.callback(close_shell)
                window = NativeWindow(until("titled native window",
                    lambda: desktop.visible_window("RL LAN Companion — SmokeReview"), seconds=40))
            print("Open the following private link in the Codex built-in browser. "
                  "In Settings & repair, expand Page order and move Play together down, then reload.", flush=True)
            print(json.loads(host.descriptor.read_bytes())["url"], flush=True)
            capture = folder / "browser-observations.json"
            print(f"Save the canvas data-smoke-observations JSON after reload to {capture}", flush=True)
            events = read_capture(capture, "the control clicks and reloaded canvas")
            epoch = verify_reload(events, original, swapped)
            until("Maps first in the engine and saved frontend.json", lambda: persisted(swapped))
            native_result = None
            if paired:
                before = controls(desktop, window, folder, engine="running")
                assert before["navigation"] == swapped, "The native controls did not receive the browser edit"
                after = controls(desktop, window, folder, "move-first-down", engine="running")
                assert after["navigation"] == original, "The native control did not restore Play first"
                until("native change in the engine and on disk", lambda: persisted(original))
                print("The native window restored Play first. Save the updated canvas observations to the same file.", flush=True)
                returned = read_capture(capture, "the native change rendered in the same tab", after=len(events))
                assert returned[:len(events)] == events and any(e.get("kind") == "layout" and
                    e.get("order") == original and e.get("epoch") == epoch for e in returned[len(events):]), returned
                events = returned
                native_result = {"before": before, "after": after}
            assert call("status")["pid"] == pid
            return {"engine_pid": pid, "observations": events,
                    "saved_navigation_after_reload": swapped, "native_round_trip": native_result}
    finally:
        try:
            if call("status").get("running"):
                call("shutdown")
                until("the disposable engine to stop", lambda: call("status") == {"running": False})
        finally:
            host.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("bin", "assets", "report"):
        parser.add_argument("--" + flag, type=Path, required=True)
    parser.add_argument("--paired", action="store_true")
    parser.add_argument("--ci-run", help="Bind the result to a pull-request run and its clean checkout")
    args = parser.parse_args()
    if args.ci_run:
        root = Path(__file__).resolve().parents[2]
        subprocess.run(["git", "diff", "--quiet", "HEAD", "--"], cwd=root, check=True)
        commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    with tempfile.TemporaryDirectory(prefix="rl-codex-ui-") as tmp:
        report = exercise(args.bin.resolve(), args.assets.resolve(), Path(tmp), args.paired)
    if args.ci_run:
        report.update(commit=commit, ci_run=args.ci_run)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print("PASS trusted rendered input, persisted page order and browser reload" +
          (" with both directions of the native exchange" if args.paired else ""))
