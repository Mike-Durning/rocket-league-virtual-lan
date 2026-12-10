"""Qualify an offline reopen on a disposable GitHub-hosted Windows display."""
import argparse
from contextlib import ExitStack, contextmanager
import ctypes as ct
from ctypes import wintypes as w
import json
import os
from pathlib import Path
import tempfile
import time

from monitor_change_contract import verify
from monitor_layout import displays, select_display, stable_change
from native_window import PhysicalPixels
from private_desktop import InputDesktop, bind, user


class DisplayMode(ct.Structure):
    # The display variant of DEVMODEW (including its 16-byte position/orientation union).
    _fields_ = [
        ("device", w.WCHAR * 32), ("spec_version", w.WORD), ("driver_version", w.WORD),
        ("size", w.WORD), ("extra", w.WORD), ("fields", w.DWORD), ("position", w.POINT),
        ("orientation", w.DWORD), ("fixed_output", w.DWORD), ("color", w.SHORT),
        ("duplex", w.SHORT), ("y_resolution", w.SHORT), ("tt_option", w.SHORT),
        ("collate", w.SHORT), ("form_name", w.WCHAR * 32), ("log_pixels", w.WORD),
        ("bits", w.DWORD), ("width", w.DWORD), ("height", w.DWORD), ("flags", w.DWORD),
        ("frequency", w.DWORD), ("icm_method", w.DWORD), ("icm_intent", w.DWORD),
        ("media", w.DWORD), ("dither", w.DWORD), ("reserved", w.DWORD * 2),
        ("panning_width", w.DWORD), ("panning_height", w.DWORD),
    ]


enum_mode = bind(user, "EnumDisplaySettingsW", w.BOOL, w.LPCWSTR, w.DWORD, ct.POINTER(DisplayMode))
change_mode = bind(user, "ChangeDisplaySettingsExW", w.LONG, w.LPCWSTR, ct.POINTER(DisplayMode),
                   w.HWND, w.DWORD, w.LPVOID)


def mode_at(device, index):
    mode = DisplayMode(size=ct.sizeof(DisplayMode))
    return mode if enum_mode(device, index, ct.byref(mode)) else None


def resolution(mode):
    return (mode.width, mode.height)


def current_bounds(device):
    entry = next(display for display in displays() if display["device"] == device)
    left, top, right, bottom = entry["bounds"]
    return (right - left, bottom - top)


def wait_bounds(device, expected):
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        if current_bounds(device) == expected:
            return True
        time.sleep(.15)
    return False


@contextmanager
def change_hosted_resolution(device):
    if (os.getenv("RUNNER_ENVIRONMENT"), os.getenv("RUNNER_OS")) != ("github-hosted", "Windows"):
        raise RuntimeError("This mode change is for a disposable GitHub-hosted Windows runner")
    original = mode_at(device, 0xffffffff)  # ENUM_CURRENT_SETTINGS
    if not original or resolution(original) != current_bounds(device):
        raise RuntimeError("Unable to verify the hosted display's current mode")
    sizes = set()
    index = 0
    while (mode := mode_at(device, index)) is not None:
        if mode.bits == original.bits and mode.width >= 800 and mode.height >= 600:
            sizes.add(resolution(mode))
        index += 1
    sizes.discard(resolution(original))
    candidates = sorted(sizes, key=lambda size: (size[0] < 1024 or size[1] < 720,
                        abs(size[0] * size[1] - original.width * original.height), size))
    mode = DisplayMode.from_buffer_copy(original)
    mode.fields = 0x80000 | 0x100000  # DM_PELSWIDTH | DM_PELSHEIGHT
    changed = False
    try:
        for size in candidates:
            mode.width, mode.height = size
            if change_mode(device, ct.byref(mode), None, 2, None) != 0:  # CDS_TEST
                continue
            if change_mode(device, ct.byref(mode), None, 0, None) == 0:
                changed = True
                if wait_bounds(device, size):
                    yield size
                    return
        raise RuntimeError(f"Windows could not apply an alternate mode. Current {resolution(original)}, candidates {candidates}")
    finally:
        if changed:
            mode.width, mode.height = resolution(original)
            if change_mode(device, ct.byref(mode), None, 0, None) or not wait_bounds(device, resolution(original)):
                raise RuntimeError("Unable to restore the disposable runner's original display mode")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--probe", action="store_true")
    parser.add_argument("--bin", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    if not args.probe and not (args.bin and args.evidence):
        parser.error("Supply --bin and --evidence to run the application qualification")
    with PhysicalPixels(), InputDesktop():
        before = displays()
        device = select_display(before)["device"]
        if args.probe:
            initial_size = current_bounds(device)
            with change_hosted_resolution(device) as changed:
                assert changed != initial_size
                print(f"Hosted display {device} changed from {initial_size} to {changed}")
            assert displays() == before, "The hosted runner did not restore its initial display setup"
            return
        evidence = args.evidence.resolve()
        evidence.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="rl-hosted-monitor-") as temporary, ExitStack() as modes:
            def change_layout(initial):
                assert initial == before
                modes.enter_context(change_hosted_resolution(device))
                return stable_change(initial, timeout=45)
            verify(args.bin.resolve(), Path(temporary), evidence, change_layout)
        assert displays() == before, "The hosted runner did not restore its initial display setup"
        result = json.loads((evidence / "monitor-after.json").read_bytes())
        print("MONITOR_RESULT=" + json.dumps(result, separators=(",", ":")))


if __name__ == "__main__":
    main()
