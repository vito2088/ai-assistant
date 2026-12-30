"""Windows title-bar hit testing and click dispatch in a temporary instance."""
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant

user = c.windll.user32
user.SetProcessDPIAware()

with Assistant() as app:
    print(app.call("screenshot"))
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
    main, = windows
    rect = w.RECT()
    assert user.GetClientRect(main, c.byref(rect))
    scale = user.GetDpiForWindow(main) / 96
    def hit(offset):
        x, y = rect.right - round(offset * scale), round(27 * scale)
        pt = w.POINT(x, y)
        assert user.ClientToScreen(main, c.byref(pt))
        local = x | (y << 16)
        user.SendMessageW(main, 0x200, 0, local)
        time.sleep(.08)
        screen = (pt.x & 65535) | (pt.y << 16)
        return user.SendMessageW(main, 0x84, 0, screen), local

    assert hit(420)[0] == 2, "expected draggable title bar"
    # Chinese temporary-instance badge and three system controls are at the right.
    area, pos = hit(276)
    print("width", rect.right, "scale", scale, "hit", area, "x", pos & 65535)
    assert area == 1, "pet button was treated as non-client title bar"
    user.SendMessageW(main, 0x201, 1, pos)
    user.SendMessageW(main, 0x202, 0, pos)
    time.sleep(.25)
    assert app.call("pet_state")["enabled"] and not user.IsWindowVisible(main)
    windows.clear()
    user.EnumWindows(collect, 0)
    pet, = windows
    pt = w.POINT(80, 60)
    assert user.ClientToScreen(pet, c.byref(pt))
    screen = (pt.x & 65535) | (pt.y << 16)
    assert user.SendMessageW(pet, 0x84, 0, screen) == 1, "panda must accept clicks"
    user.SendMessageW(pet, 0x201, 1, 80 | (60 << 16))
    user.SendMessageW(pet, 0x202, 0, 80 | (60 << 16))
    time.sleep(user.GetDoubleClickTime()/1000 + .25)
    windows.clear()
    user.EnumWindows(collect, 0)
    titles = []
    for win in windows:
        name = c.create_unicode_buffer(100)
        user.GetClassNameW(win, name, 100)
        titles.append(name.value)
    user.PostMessageW(pet, 0x1f, 0, 0)  # WM_CANCELMODE
    time.sleep(.2)
    assert "#32768" in titles, titles
    user.SendMessageW(pet, 0x203, 1, 80 | (60 << 16))
    time.sleep(.25)
    assert not app.call("pet_state")["enabled"] and user.IsWindowVisible(main)
    print("Pet click and restore OK")
