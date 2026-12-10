"""Own a Windows fixture shell and identify its window on a private or interactive desktop."""
import _winapi
import ctypes as ct
from ctypes import wintypes as w
from contextlib import contextmanager
import subprocess
import uuid


class StartupInfo(ct.Structure):
    _fields_ = [
        ("cb", w.DWORD), ("lpReserved", w.LPWSTR), ("lpDesktop", w.LPWSTR), ("lpTitle", w.LPWSTR),
        ("dwX", w.DWORD), ("dwY", w.DWORD), ("dwXSize", w.DWORD), ("dwYSize", w.DWORD),
        ("dwXCountChars", w.DWORD), ("dwYCountChars", w.DWORD), ("dwFillAttribute", w.DWORD),
        ("dwFlags", w.DWORD), ("wShowWindow", w.WORD), ("cbReserved2", w.WORD),
        ("lpReserved2", w.LPVOID), ("hStdInput", w.HANDLE), ("hStdOutput", w.HANDLE),
        ("hStdError", w.HANDLE),
    ]


class ProcessInfo(ct.Structure):
    _fields_ = [("hProcess", w.HANDLE), ("hThread", w.HANDLE),
                ("dwProcessId", w.DWORD), ("dwThreadId", w.DWORD)]


def bind(library, name, result, *arguments):
    function = getattr(library, name)
    function.restype = result
    function.argtypes = arguments
    return function


user = ct.WinDLL("user32", use_last_error=True)
kernel = ct.WinDLL("kernel32", use_last_error=True)
visit_window = ct.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
create_desktop = bind(user, "CreateDesktopW", w.HANDLE, w.LPCWSTR, w.LPCWSTR, w.LPVOID,
                      w.DWORD, w.DWORD, w.LPVOID)
close_desktop = bind(user, "CloseDesktop", w.BOOL, w.HANDLE)
enum_windows = bind(user, "EnumDesktopWindows", w.BOOL, w.HANDLE, visit_window, w.LPARAM)
window_title = bind(user, "GetWindowTextW", ct.c_int, w.HWND, w.LPWSTR, ct.c_int)
window_owner = bind(user, "GetWindowThreadProcessId", w.DWORD, w.HWND, ct.POINTER(w.DWORD))
is_visible = bind(user, "IsWindowVisible", w.BOOL, w.HWND)
create_process = bind(kernel, "CreateProcessW", w.BOOL, w.LPCWSTR, w.LPWSTR, w.LPVOID, w.LPVOID,
                      w.BOOL, w.DWORD, w.LPVOID, w.LPCWSTR, ct.POINTER(StartupInfo), ct.POINTER(ProcessInfo))


class PrivateDesktop:
    def __init__(self):
        self.name = f"RLLanTest-{uuid.uuid4().hex}"
        self.handle = None
        self.shell = None

    def __enter__(self):
        # DESKTOP_READOBJECTS | CREATEWINDOW | CREATEMENU | ENUMERATE | WRITEOBJECTS
        self.handle = create_desktop(self.name, None, None, 0, 0xC7, None)
        if not self.handle:
            raise ct.WinError(ct.get_last_error())
        return self

    def _spawn(self, command, env=None, cwd=None):
        startup = StartupInfo(cb=ct.sizeof(StartupInfo), lpDesktop=self.name)
        process = ProcessInfo()
        line = ct.create_unicode_buffer(subprocess.list2cmdline(command))
        block = None
        if env is not None:
            pairs = sorted(env.items(), key=lambda pair: pair[0].casefold())
            block = ct.create_unicode_buffer("\0".join(f"{key}={value}" for key, value in pairs) + "\0")
        if not create_process(str(command[0]), line, None, None, False, 0x400 if block is not None else 0,
                              block, str(cwd) if cwd is not None else None,
                              ct.byref(startup), ct.byref(process)):
            raise ct.WinError(ct.get_last_error())
        _winapi.CloseHandle(process.hThread)
        return process

    def launch_shell(self, command, *, env=None, cwd=None):
        assert self.shell is None
        process = self._spawn(command, env, cwd)
        self.shell = process.hProcess
        return process.dwProcessId

    @contextmanager
    def command(self, command):
        """Keep helpers on this desktop and release the owned process on every exit path."""
        process = self._spawn(command)
        try:
            yield process.hProcess
        finally:
            if _winapi.WaitForSingleObject(process.hProcess, 0) == _winapi.WAIT_TIMEOUT:
                _winapi.TerminateProcess(process.hProcess, 1)
                _winapi.WaitForSingleObject(process.hProcess, 10000)
            _winapi.CloseHandle(process.hProcess)

    def run_command(self, command, timeout_ms=15000):
        """Keep secondary activation and UI inspection on the fixture desktop."""
        with self.command(command) as handle:
            if _winapi.WaitForSingleObject(handle, timeout_ms) == _winapi.WAIT_TIMEOUT:
                raise TimeoutError(f"Fixture timed out running {command[0]}")
            return _winapi.GetExitCodeProcess(handle)

    def visible_window(self, title):
        found = []
        @visit_window
        def inspect(hwnd, _):
            caption = ct.create_unicode_buffer(256)
            window_title(hwnd, caption, len(caption))
            if caption.value == title and is_visible(hwnd):
                owner = w.DWORD()
                window_owner(hwnd, ct.byref(owner))
                found.append({"hwnd": hwnd, "pid": owner.value, "title": caption.value})
            return True
        ct.set_last_error(0)
        if not enum_windows(self.handle, inspect, 0) and (error := ct.get_last_error()):
            raise ct.WinError(error)
        assert len(found) <= 1, found
        return next(iter(found), None)

    def disconnect_shell(self):
        if self.shell is not None:
            if _winapi.WaitForSingleObject(self.shell, 0) == _winapi.WAIT_TIMEOUT:
                _winapi.TerminateProcess(self.shell, 1)
                assert _winapi.WaitForSingleObject(self.shell, 10000) == _winapi.WAIT_OBJECT_0
            _winapi.CloseHandle(self.shell)
            self.shell = None

    def wait_shell(self, timeout_ms):
        return self.shell is None or _winapi.WaitForSingleObject(self.shell, timeout_ms) == _winapi.WAIT_OBJECT_0

    def __exit__(self, *_):
        try:
            self.disconnect_shell()
        finally:
            if not close_desktop(self.handle):
                raise ct.WinError(ct.get_last_error())


class InputDesktop(PrivateDesktop):
    """Run the same scoped fixture against the operator's actual monitor or Explorer tray."""
    def __enter__(self):
        open_input = bind(user, "OpenInputDesktop", w.HANDLE, w.DWORD, w.BOOL, w.DWORD)
        object_info = bind(user, "GetUserObjectInformationW", w.BOOL, w.HANDLE, ct.c_int, w.LPVOID,
                           w.DWORD, ct.POINTER(w.DWORD))
        self.handle = open_input(0, False, 0x41)  # Enumerate and read objects.
        if not self.handle:
            raise ct.WinError(ct.get_last_error())
        name, length = ct.create_unicode_buffer(256), w.DWORD()
        if not object_info(self.handle, 2, name, ct.sizeof(name), ct.byref(length)):
            error = ct.WinError(ct.get_last_error())
            close_desktop(self.handle)
            raise error
        self.name = name.value
        return self
