"""Read the client pixels of one verified fixture HWND through Windows PrintWindow."""
import ctypes as ct
from ctypes import wintypes as w

from native_window import checked
from private_desktop import bind, user


class BitmapInfo(ct.Structure):
    _fields_ = [
        ("size", w.DWORD), ("width", w.LONG), ("height", w.LONG),
        ("planes", w.WORD), ("bits", w.WORD), ("compression", w.DWORD),
        ("image_bytes", w.DWORD), ("x_resolution", w.LONG), ("y_resolution", w.LONG),
        ("colors", w.DWORD), ("important_colors", w.DWORD),
    ]


gdi = ct.WinDLL("gdi32", use_last_error=True)
new_context = bind(gdi, "CreateCompatibleDC", w.HDC, w.HDC)
new_bitmap = bind(gdi, "CreateDIBSection", w.HBITMAP, w.HDC, ct.POINTER(BitmapInfo),
                  w.UINT, ct.POINTER(ct.c_void_p), w.HANDLE, w.DWORD)
select = bind(gdi, "SelectObject", w.HGDIOBJ, w.HDC, w.HGDIOBJ)
delete_bitmap = bind(gdi, "DeleteObject", w.BOOL, w.HGDIOBJ)
delete_context = bind(gdi, "DeleteDC", w.BOOL, w.HDC)
flush = bind(gdi, "GdiFlush", w.BOOL)
print_window = bind(user, "PrintWindow", w.BOOL, w.HWND, w.HDC, w.UINT)


class ClientFrame:
    def __init__(self, window):
        self.window = window
        self.width, self.height = window.geometry()["client_px"]
        self.context = self.bitmap = self.previous = None
        self.pixels = ct.c_void_p()

    def __enter__(self):
        info = BitmapInfo(size=ct.sizeof(BitmapInfo), width=self.width, height=-self.height,
                          planes=1, bits=32)
        self.context = checked(new_context(None))
        try:
            self.bitmap = checked(new_bitmap(self.context, ct.byref(info), 0,
                                             ct.byref(self.pixels), None, 0))
            self.previous = checked(select(self.context, self.bitmap))
            return self
        except BaseException:
            self.__exit__()
            raise

    def capture(self):
        # PW_CLIENTONLY | PW_RENDERFULLCONTENT requests this window's content from its owner.
        checked(print_window(self.window.handle(), self.context, 3))
        checked(flush())

    def region(self, left, top, width, height):
        assert 0 <= left < left + width <= self.width and 0 <= top < top + height <= self.height
        start = self.pixels.value + (top * self.width + left) * 4
        return b"".join(ct.string_at(start + row * self.width * 4, width * 4) for row in range(height))

    def __exit__(self, *_):
        if self.previous:
            checked(select(self.context, self.previous))
        if self.bitmap:
            checked(delete_bitmap(self.bitmap))
        checked(delete_context(self.context))
