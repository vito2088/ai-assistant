"""Check the temporary main window's native shape before and after maximize."""
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant

user = c.windll.user32
user.SetProcessDPIAware()


def check_shape(hwnd, maximized):
    for _ in range(50):
        time.sleep(0.05)
        if bool(user.IsZoomed(hwnd)) != maximized:
            continue
        if sys.getwindowsversion().build >= 22000:
            pref = c.c_int()
            assert c.windll.dwmapi.DwmGetWindowAttribute(hwnd, 33, c.byref(pref), 4) == 0
            assert pref.value == 2
            return
        if maximized:
            return
        # DWMWA_NCRENDERING_ENABLED must be false to avoid a second square frame.
        native_frame = w.BOOL()
        assert c.windll.dwmapi.DwmGetWindowAttribute(hwnd, 1, c.byref(native_frame), 4) == 0
        assert not native_frame.value
        client = w.RECT()
        origin = w.POINT()
        assert user.GetClientRect(hwnd, c.byref(client))
        assert user.ClientToScreen(hwnd, c.byref(origin))
        edge = round(16 * user.GetDpiForWindow(hwnd) / 96)
        left, right = edge, client.right - edge - 1
        top, bottom = edge, client.bottom - edge - 1
        mid_x, mid_y = client.right // 2, client.bottom // 2
        for x, y, hit in [
            (left, top, 13), (right, top, 14), (left, bottom, 16), (right, bottom, 17),
            (left, mid_y, 10), (right, mid_y, 11), (mid_x, top, 12), (mid_x, bottom, 15),
        ]:
            pos = ((origin.y + y) << 16) | ((origin.x + x) & 0xffff)
            assert user.SendMessageW(hwnd, 0x84, 0, pos) == hit, (x, y, hit)
        return
    raise AssertionError(f"Unexpected window shape, maximized={maximized}")


with Assistant() as app:
    app.call("state")
    windows = []

    @c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def collect(handle, _):
        pid = w.DWORD()
        hwnd = w.HWND(handle)
        user.GetWindowThreadProcessId(hwnd, c.byref(pid))
        if pid.value == app.process.pid and user.IsWindowVisible(hwnd):
            windows.append(hwnd)
        return True

    user.EnumWindows(collect, 0)
    hwnd, = windows
    for enabled in (True, False):
        app.call("set_topmost", enabled=enabled)
        assert app.call("state")["topmost"] == enabled
        assert bool(user.GetWindowLongW(hwnd, -20) & 8) == enabled
    check_shape(hwnd, False)
    print(app.call("screenshot"))
    user.ShowWindow(hwnd, 3)
    check_shape(hwnd, True)
    print(app.call("screenshot"))
    user.ShowWindow(hwnd, 9)
    check_shape(hwnd, False)
    user.SetWindowPos(hwnd, None, 0, 0, 1250, 900, 0x16)
    check_shape(hwnd, False)
    print(app.call("screenshot"))
