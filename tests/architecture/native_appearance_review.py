"""Observe shared settings in a real browser tab and a private native window."""
import argparse
import json
from pathlib import Path
import tempfile
import time

from native_window import NativeWindow
from native_window_contract import controls
from on_demand_contract import wait_for
from paired_host import PairedHost
from private_desktop import PrivateDesktop


def wait_for_appearance(host, theme, navigation, previous=None):
    deadline = time.monotonic() + 240
    while time.monotonic() < deadline:
        settings = host.submit("get_settings")["Ok"]["frontend"]
        if settings["theme"] == theme and settings["navigation"] == navigation:
            return settings
        if previous and (settings["theme"], settings["navigation"]) != previous:
            raise AssertionError(f"Another edit arrived while waiting for browser confirmation: {settings}")
        time.sleep(0.5)
    raise TimeoutError(f"Waiting for {theme} and {navigation}, most recent settings were {settings}")


def review(binaries, assets, directory):
    profile = directory / "AppearanceReview"
    exe = binaries / "rl-desktop.exe"
    host = PairedHost(binaries, profile, assets, directory)
    try:
        host.start()
        with PrivateDesktop() as desktop:
            marker = directory / "connected"
            desktop.launch_shell([exe, "--profile", profile, "--health-file", marker])
            try:
                wait_for(marker.exists, seconds=45)
                native = NativeWindow(wait_for(lambda: desktop.visible_window("RL LAN Companion — AppearanceReview")))
                initial = controls(desktop, native, directory, engine="running")
                original = initial["navigation"]
                assert initial["theme"] == "system" and original[:2] == ["play", "maps"], initial
                swapped = [original[1], original[0], *original[2:]]
                engine = host.submit("status")["Ok"]
                print("Open the pairing link in the Codex browser. In Settings select Dark, "
                      "then open Page order and move Play together down.", flush=True)
                print(json.loads(host.descriptor.read_text(encoding="utf8"))["url"], flush=True)
                from_browser = wait_for_appearance(host, "dark", swapped)
                received = controls(desktop, native, directory, engine="running")
                assert received["theme"] == "dark" and received["navigation"] == swapped, received
                moved = controls(desktop, native, directory, "move-first-down")
                assert moved["theme"] == "dark" and moved["navigation"] == original, moved
                reply = controls(desktop, native, directory, "light")
                assert reply["theme"] == "light" and reply["navigation"] == original, reply
                from_native = wait_for_appearance(host, "light", original)
                print("Native received Dark and Maps first. In the same browser tab verify Light "
                      "and Play together first, then select System to finish.", flush=True)
                acknowledged = wait_for_appearance(host, "system", original, previous=("light", original))
                assert received["graphics_pid"] == reply["graphics_pid"]
                return {"engine_pid": engine["pid"], "profile": engine["profile"], "initial": initial,
                        "browser_edit": from_browser, "native_observation": received,
                        "native_edit": reply, "engine_after_native_edit": from_native,
                        "browser_acknowledged": acknowledged}
            finally:
                desktop.run_command([exe, "--profile", profile, "--exit-shell"])
                assert desktop.wait_shell(15000), "Fixture shell failed to exit"
    finally:
        try:
            if host.cookie and host.submit("status")["Ok"].get("running"):
                host.submit("shutdown")
                wait_for(lambda: not host.submit("status")["Ok"]["running"])
        finally:
            host.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--assets", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="rl-appearance-review-") as folder:
        result = review(args.bin.resolve(), args.assets.resolve(), Path(folder))
    args.report.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")
    print("PASS appearance and navigation exchanged between the Windows window and paired browser")
