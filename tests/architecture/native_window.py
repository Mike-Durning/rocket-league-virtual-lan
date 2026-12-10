"""Observe and exercise only a verified private-desktop fixture window, in physical pixels."""
import ctypes as ct
from ctypes import wintypes as w
import time

from private_desktop import bind, user, window_owner, window_title


class MonitorInfo(ct.Structure):
    _fields_ = [("size", w.DWORD), ("monitor", w.RECT), ("work", w.RECT), ("flags", w.DWORD)]


get_outer = bind(user, "GetWindowRect", w.BOOL, w.HWND, ct.POINTER(w.RECT))
get_client = bind(user, "GetClientRect", w.BOOL, w.HWND, ct.POINTER(w.RECT))
get_dpi = bind(user, "GetDpiForWindow", w.UINT, w.HWND)
set_thread_dpi = bind(user, "SetThreadDpiAwarenessContext", w.HANDLE, w.HANDLE)
nearest_monitor = bind(user, "MonitorFromWindow", w.HANDLE, w.HWND, w.DWORD)
monitor_at = bind(user, "MonitorFromPoint", w.HANDLE, w.POINT, w.DWORD)
system_metric = bind(user, "GetSystemMetrics", ct.c_int, ct.c_int)
get_monitor = bind(user, "GetMonitorInfoW", w.BOOL, w.HANDLE, ct.POINTER(MonitorInfo))
iconic = bind(user, "IsIconic", w.BOOL, w.HWND)
zoomed = bind(user, "IsZoomed", w.BOOL, w.HWND)
show_async = bind(user, "ShowWindowAsync", w.BOOL, w.HWND, ct.c_int)
set_position = bind(user, "SetWindowPos", w.BOOL, w.HWND, w.HWND, ct.c_int, ct.c_int,
                    ct.c_int, ct.c_int, w.UINT)
post = bind(user, "PostMessageW", w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)


def checked(ok):
    if not ok:
        raise ct.WinError(ct.get_last_error())
    return ok


class PhysicalPixels:
    def __enter__(self):
        self.previous = checked(set_thread_dpi(-4))  # PER_MONITOR_AWARE_V2
        return self

    def __exit__(self, *_):
        checked(set_thread_dpi(self.previous))


def coordinates(rect):
    return [rect.left, rect.top, rect.right, rect.bottom]


def wait_geometry(window, condition, label):
    end = time.monotonic() + 12
    while True:
        state = window.geometry()
        if condition(state):
            return state
        assert time.monotonic() < end, (label, state)
        time.sleep(.06)


def centered(state):
    x, y, right, bottom = state["outer_px"]
    left, top, edge, base = state["work_area_px"]
    return (not state["maximized"] and not state["minimized"] and
            left - 1 <= x < right <= edge + 1 and top - 1 <= y < bottom <= base + 1 and
            abs((x + right) - (left + edge)) <= 4 and abs((y + bottom) - (top + base)) <= 4)


def verify_default_fit(state):
    x, y, right, bottom = state["outer_px"]
    left, top, edge, base = state["work_area_px"]
    cw, ch = state["client_px"]
    frame_w, frame_h = right - x - cw, bottom - y - ch
    cap_w, cap_h = .75 * (edge - left) - frame_w, .75 * (base - top) - frame_h
    min_h = max(380, 600 * 9 / 16) * state["dpi"] / 96
    if cap_h >= min_h and cap_w >= min_h * 16 / 9:
        assert abs(cw * 9 / 16 - ch) <= 1 and cw <= cap_w + 1 and ch <= cap_h + 1, state
        assert min(abs(cap_w - cw), abs(cap_h - ch)) <= 1, state


class NativeWindow:
    def __init__(self, record):
        self.hwnd, self.pid, self.title = record["hwnd"], record["pid"], record["title"]

    def handle(self):
        caption, owner = ct.create_unicode_buffer(256), w.DWORD()
        checked(window_owner(self.hwnd, ct.byref(owner)))
        window_title(self.hwnd, caption, len(caption))
        assert owner.value == self.pid and caption.value == self.title, "Fixture window was replaced"
        return self.hwnd

    def geometry(self):
        hwnd = self.handle()
        outer, client = w.RECT(), w.RECT()
        info = MonitorInfo(size=ct.sizeof(MonitorInfo))
        checked(get_outer(hwnd, ct.byref(outer)))
        checked(get_client(hwnd, ct.byref(client)))
        checked(get_monitor(checked(nearest_monitor(hwnd, 2)), ct.byref(info)))
        return {"hwnd": hwnd, "pid": self.pid, "outer_px": coordinates(outer),
                "client_px": [client.right, client.bottom], "work_area_px": coordinates(info.work),
                "dpi": checked(get_dpi(hwnd)), "minimized": bool(iconic(hwnd)), "maximized": bool(zoomed(hwnd))}

    def resize_client(self, width, height):
        geometry = self.geometry()
        x, y, right, bottom = geometry["outer_px"]
        cw, ch = geometry["client_px"]
        # Resize the existing decorated window without activating or moving it.
        flags = 0x4000 | 0x0010 | 0x0004 | 0x0002
        checked(set_position(self.handle(), None, 0, 0, right - x - cw + width,
                             bottom - y - ch + height, flags))

    def move_beyond_displays(self):
        # Place only the disposable HWND beyond the right edge of the Windows virtual screen.
        x = system_metric(76) + system_metric(78) + 400  # SM_XVIRTUALSCREEN + SM_CXVIRTUALSCREEN
        y = self.geometry()["work_area_px"][1] + 96
        assert not monitor_at(w.POINT(x, y), 0)
        flags = 0x4000 | 0x0010 | 0x0004 | 0x0001  # asynchronous, no activate, Z order, or resize
        checked(set_position(self.handle(), None, x, y, 0, 0, flags))
        return [x, y]

    def minimize(self):
        checked(show_async(self.handle(), 6))

    def maximize(self):
        checked(show_async(self.handle(), 3))

    def close(self):
        checked(post(self.handle(), 0x0010, 0, 0))  # Standard WM_CLOSE from the title-bar X.
