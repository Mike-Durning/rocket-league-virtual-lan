"""Time native input through an exact match of rendered heading pixels."""
import _winapi
from contextlib import contextmanager
import ctypes as ct
from ctypes import wintypes as w
from dataclasses import dataclass
import hashlib
import json
import msvcrt
from pathlib import Path
import shutil
import time
import uuid

from native_window import checked, post
from private_desktop import bind, kernel, user


screen_to_client = bind(user, "ScreenToClient", w.BOOL, w.HWND, ct.POINTER(w.POINT))
query_counter = bind(kernel, "QueryPerformanceCounter", w.BOOL, ct.POINTER(ct.c_longlong))
query_frequency = bind(kernel, "QueryPerformanceFrequency", w.BOOL, ct.POINTER(ct.c_longlong))


def ticks(read):
    value = ct.c_longlong()
    checked(read(ct.byref(value)))
    return value.value


@contextmanager
def navigation_controls(desktop, window):
    name = f"RLLanNavigation-{uuid.uuid4().hex}"
    helper = Path(__file__).with_name("navigation_controls.ps1")
    command = [shutil.which("powershell.exe"), "-NoLogo", "-NoProfile", "-NonInteractive",
               "-WindowStyle", "Hidden", "-File", helper, "-Window", str(window.handle()),
               "-GraphicsPid", str(window.pid), "-Title", window.title, "-PipeName", name]
    with desktop.command(command) as process:
        end = time.monotonic() + 12
        while True:
            try:
                pipe = open(fr"\\.\pipe\{name}", "r+b", buffering=0)
                break
            except FileNotFoundError:
                assert time.monotonic() < end and _winapi.GetExitCodeProcess(process) == 259, \
                    "Native navigation helper failed to start"
                time.sleep(.04)
        with pipe:
            yield pipe
            pipe.write(b"exit\n")
            assert _winapi.WaitForSingleObject(process, 5000) == _winapi.WAIT_OBJECT_0
            assert _winapi.GetExitCodeProcess(process) == 0


def result(pipe):
    handle = msvcrt.get_osfhandle(pipe.fileno())
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        buffered, available, _ = _winapi.PeekNamedPipe(handle, 8192)
        end = buffered.find(b"\n")
        if end >= 0:
            data = json.loads(pipe.read(end + 1))
            assert "error" not in data, data
            return data
        assert available < 8192, "Oversized native navigation helper response"
        time.sleep(.01)
    raise TimeoutError("Native navigation helper did not finish its request")


def client_point(hwnd, x, y):
    point = w.POINT(round(x), round(y))
    checked(screen_to_client(hwnd, ct.byref(point)))
    return point.x, point.y


@dataclass
class PageTarget:
    key: str
    label: str
    tab_y: float
    region: tuple
    pixels: bytes

    def evidence(self):
        return {"page": self.key, "heading": self.label, "tab_top_screen_px": self.tab_y, "heading_region_px": self.region,
                "heading_bgra_sha256": hashlib.sha256(self.pixels).hexdigest()}


def calibrate(controls, frame, page):
    controls.write(f"bounds {page}\n".encode())
    bounds = result(controls)
    hwnd = frame.window.handle()
    left, top = client_point(hwnd, *bounds["heading"][:2])
    right, bottom = client_point(hwnd, *bounds["heading"][2:])
    region = (left, top, right - left, bottom - top)
    previous = None
    end = time.monotonic() + 4
    while time.monotonic() < end:
        frame.capture()
        pixels = frame.region(*region)
        if pixels == previous and len(set(zip(pixels[0::4], pixels[1::4], pixels[2::4]))) >= 5:
            return PageTarget(page, bounds["label"], bounds["tab_y"], region, pixels)
        previous = pixels
        time.sleep(.04)
    raise AssertionError(f"Windows did not return a stable rendered heading for {page} at {region}")


def press_key(hwnd, virtual_key, scan_code):
    key_data = (scan_code << 16) | 1
    checked(post(hwnd, 0x0100, virtual_key, key_data))  # WM_KEYDOWN
    checked(post(hwnd, 0x0101, virtual_key, key_data | 0xC0000000))  # WM_KEYUP


def navigate(controls, frame, source, target, status, input_kind):
    details = {}
    frame.capture()
    assert frame.region(*source.region) == source.pixels, f"Starting heading did not match {source.label}"
    assert frame.region(*target.region) != target.pixels, f"{target.label} was already visible"
    before = status()
    frequency = ticks(query_frequency)
    if input_kind == "keyboard":
        hwnd = frame.window.handle()
        virtual_key, scan_code = (0x26, 0x148) if target.tab_y < source.tab_y else (0x28, 0x150)
        arrow = ticks(query_counter)
        press_key(hwnd, virtual_key, scan_code)  # Up or Down, following the actual sidebar layout.
        controls.write(f"await-focus {target.key}\n".encode())
        assert result(controls)["focus"], f"Arrow did not focus {target.key}"
        start = ticks(query_counter)
        details["arrow_to_observed_focus_ms"] = round((start - arrow) * 1000 / frequency, 3)
        press_key(hwnd, 0x0D, 0x1C)  # Return activates the focused tab.
    else:
        controls.write(f"select {target.key}\n".encode())
    end = time.monotonic() + 4
    reads = 0
    while True:
        frame.capture()
        reads += 1
        if frame.region(*target.region) == target.pixels:
            observed = ticks(query_counter)
            break
        assert time.monotonic() < end, f"Native navigation did not paint {target.label}"
        time.sleep(.001)
    if input_kind == "keyboard":
        details["arrow_to_destination_pixels_ms"] = round((observed - arrow) * 1000 / frequency, 3)
    else:
        action = result(controls)
        assert action["frequency"] == frequency
        start = action["start"]
        details["uia_call_ms"] = round((action["returned"] - start) * 1000 / frequency, 3)
    elapsed = (observed - start) * 1000 / frequency
    assert elapsed > 0, (start, observed)
    return {"to": target.key, "action_to_pixels_ms": round(elapsed, 3), "captures": reads,
            **details, "before": before, "after": status()}
