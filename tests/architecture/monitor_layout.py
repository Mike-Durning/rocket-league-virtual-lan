"""Read real Windows display layouts for the monitor recovery fixtures."""
import ctypes as ct
from ctypes import wintypes as w
import time

from native_window import MonitorInfo, checked, coordinates, get_monitor
from private_desktop import bind, user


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


def select_display(monitors, device=None):
    if device is None:
        return next(m for m in monitors if m["primary"])
    for monitor in monitors:
        if monitor["device"].rsplit("\\", 1)[-1].casefold() == device.rsplit("\\", 1)[-1].casefold():
            return monitor
    raise ValueError(f"Display {device!r} is unavailable. Attached displays: {[m['device'] for m in monitors]}")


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
