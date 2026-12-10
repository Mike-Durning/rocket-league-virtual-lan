"""Restore a real native window offline after the operator changes the Windows display setup."""
import argparse
import ctypes as ct
from ctypes import wintypes as w
import json
from pathlib import Path
import subprocess
import tempfile
import time

from native_window import (MonitorInfo, NativeWindow, PhysicalPixels, centered, checked,
                           coordinates, get_monitor, set_position, wait_geometry)
from native_window_contract import controls
from on_demand_contract import observe_exit, wait_for
from private_desktop import InputDesktop, bind, user


class DisplayInfo(ct.Structure):
    _fields_ = MonitorInfo._fields_ + [("device", w.WCHAR * 32)]


visit_monitor = ct.WINFUNCTYPE(w.BOOL, w.HANDLE, w.HDC, ct.POINTER(w.RECT), w.LPARAM)
enumerate_monitors = bind(user, "EnumDisplayMonitors", w.BOOL, w.HDC, ct.POINTER(w.RECT), visit_monitor, w.LPARAM)


def displays():
    attached = []
    @visit_monitor
    def collect(monitor, *_):
        info = DisplayInfo(size=ct.sizeof(DisplayInfo))
        if not get_monitor(monitor, ct.cast(ct.byref(info), ct.POINTER(MonitorInfo))):
            return False
        attached.append({"device": info.device, "primary": bool(info.flags & 1),
                         "bounds": coordinates(info.monitor), "work_area": coordinates(info.work)})
        return True
    checked(enumerate_monitors(None, None, collect, 0))
    return sorted(attached, key=lambda item: item["device"])


def stable_change(before, timeout=None):
    def layout(monitors):
        return [(m["device"], m["bounds"], m["primary"]) for m in monitors]
    previous, changed_at = None, None
    deadline = time.monotonic() + timeout if timeout is not None else None
    while deadline is None or time.monotonic() < deadline:
        current = displays()
        if current and layout(current) != layout(before):
            if current != previous:
                changed_at = time.monotonic()
            elif time.monotonic() - changed_at >= 18:
                return current
        else:
            changed_at = None
        previous = current
        time.sleep(1)
    raise TimeoutError("Windows did not report a stable change to the display configuration")


def save(path, value):
    pending = path.with_suffix(".tmp")
    pending.write_text(json.dumps(value, indent=2) + "\n", encoding="utf8")
    pending.replace(path)


def verify(binaries, folder, evidence, change_layout=stable_change):
    profile, marker = folder / "MonitorReview", folder / "connected"
    desktop_exe = binaries / "rl-desktop.exe"
    title = f"RL LAN Companion — {profile.name}"

    def call(name):
        result = subprocess.run([binaries / "rl-cli.exe", "--profile", profile, name],
                                check=True, capture_output=True, encoding="utf8", timeout=20)
        return json.loads(result.stdout)

    with PhysicalPixels(), InputDesktop() as desktop:
        before = displays()
        selected = next((m for m in before if not m["primary"]), before[0])
        def window():
            return NativeWindow(wait_for(lambda: desktop.visible_window(title)))

        def close_window(view):
            with observe_exit(view.pid) as exited:
                view.close()
                assert exited(20000)

        def reopen_offline():
            assert call("status") == {"running": False}
            assert desktop.run_command([desktop_exe, "--profile", profile]) == 76
            view = window()
            geometry = wait_geometry(view, centered, "visible centered normal window")
            ui = controls(desktop, view, folder, engine="stopped")
            assert call("status") == {"running": False}
            return view, geometry, ui

        shell = desktop.launch_shell([desktop_exe, "--profile", profile, "--health-file", marker])
        try:
            wait_for(marker.exists, seconds=45)
            first = window()
            wait_geometry(first, centered, "initial placement")
            initial = controls(desktop, first, folder, engine="running")
            theme = "light" if initial["theme"] != "light" else "dark"
            assert controls(desktop, first, folder, theme)["theme"] == theme
            left, top, right, bottom = selected["work_area"]
            checked(set_position(first.handle(), None, left + 40, top + 44, 0, 0, 0x4015))
            moved = wait_geometry(first, lambda s: s["work_area_px"] == selected["work_area"], "chosen display")
            scale = moved["dpi"] / 96
            target = [min(round(scale * 780), right - left - 100), min(round(scale * 460), bottom - top - 120)]
            first.resize_client(*target)
            sized = wait_geometry(first, lambda s: s["client_px"] == target, "distinct saved client size")
            def saved_placement():
                saved = call("get_settings")["frontend"]["window"]
                if saved and left <= saved["x"] < right and top <= saved["y"] < bottom:
                    if all(abs(saved[key] * scale - pixels) <= 1 for key, pixels in zip(("width", "height"), target)):
                        return saved
            saved = wait_for(saved_placement)
            close_window(first)
            call("shutdown")
            wait_for(lambda: call("status") == {"running": False})
            baseline, geometry, ui = reopen_offline()
            assert geometry["work_area_px"] == selected["work_area"] and ui["theme"] == theme
            assert all(abs(a-b) <= 1 for a, b in zip(geometry["client_px"], target))
            close_window(baseline)
            ready = {"displays": before, "saved_display": selected, "saved": saved, "theme": theme,
                     "resized": sized, "verified_offline": geometry, "baseline_controls": ui,
                     "engine_after_close": call("status"), "shell_pid": shell, "desktop": desktop.name,
                     "profile": str(profile)}
            assert ready["engine_after_close"] == {"running": False}
            save(evidence / "monitor-before.json", ready)
            print("READY", json.dumps(selected), flush=True)
            after = change_layout(before)
            recovered, geometry, ui = reopen_offline()
            assert ui["theme"] == theme and ui["navigation"] == ready["baseline_controls"]["navigation"]
            assert any(geometry["work_area_px"] == m["work_area"] for m in after)
            width, height = geometry["client_px"]
            outer = geometry["outer_px"]
            area = geometry["work_area_px"]
            frame = (outer[2] - outer[0] - width, outer[3] - outer[1] - height)
            for size, points, extent, trim in zip((width, height), (saved["width"], saved["height"]),
                                                  (area[2] - area[0], area[3] - area[1]), frame):
                assert abs(size - min(points * geometry["dpi"] / 96, extent - trim)) <= 2, geometry
            assert displays() == after
            close_window(recovered)
            result = {"before": ready, "after_displays": after, "offline_reopen": geometry, "controls": ui,
                      "visible_and_centered": True, "engine_after_reopen": call("status")}
            assert result["engine_after_reopen"] == {"running": False}
            save(evidence / "monitor-after.json", result)
        finally:
            if not desktop.wait_shell(0):
                desktop.run_command([desktop_exe, "--profile", profile, "--exit-shell"])
                assert desktop.wait_shell(20000)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    args.evidence.mkdir(parents=True, exist_ok=True)
    root = Path(__file__).resolve().parents[2] / ".local" / "qualification"
    root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="monitor-change-", dir=root) as folder:
        verify(args.bin.resolve(), Path(folder), args.evidence.resolve())
    print("PASS offline window restored on the changed Windows display configuration")
