"""Exercise Windows caption hit testing and close only our temporary window."""
import ctypes as c
from ctypes import wintypes as w
import os
import sys
from pathlib import Path
import subprocess
import time

user = c.windll.user32
user.SetProcessDPIAware()
user.SendMessageW.argtypes = (w.HWND, w.UINT, w.WPARAM, w.LPARAM)
user.SendMessageW.restype = c.c_ssize_t
exe = os.environ.get("ASSISTANT_TEST_EXE") or str(Path(os.environ["CARGO_TARGET_DIR"]) / "debug/assistant-native.exe")
process = subprocess.Popen([exe, "--temporary"])
windows = []

@c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
def collect(handle, _):
    pid = w.DWORD()
    hwnd = w.HWND(handle)
    user.GetWindowThreadProcessId(hwnd, c.byref(pid))
    if pid.value == process.pid and user.IsWindowVisible(hwnd):
        windows.append(hwnd)
    return True

def point(x, y):
    return ((y & 65535) << 16) | (x & 65535)

try:
    for _ in range(100):
        user.EnumWindows(collect, 0)
        if windows:
            break
        time.sleep(.1)
    hwnd, = windows
    time.sleep(.65)
    rect, origin = w.RECT(), w.POINT()
    assert user.GetClientRect(hwnd, c.byref(rect))
    assert user.ClientToScreen(hwnd, c.byref(origin))
    scale = user.GetDpiForWindow(hwnd) / 96
    inset = 16 if sys.getwindowsversion().build < 22000 else 0
    def hit(offset):
        x, y = rect.right - round((offset+inset) * scale), round((27+inset) * scale)
        pos = point(origin.x + x, origin.y + y)
        return user.SendMessageW(hwnd, 0x84, 0, pos), pos
    for distance, expected in [(85, 8), (51, 9), (17, 20)]:
        actual, _ = hit(distance)
        assert actual == expected, (distance, expected, actual)
    if "--maximize" in sys.argv:
        user.ShowWindow(hwnd, 3)
        time.sleep(.6)
        assert user.IsZoomed(hwnd)
        assert user.GetClientRect(hwnd, c.byref(rect))
        origin = w.POINT()
        assert user.ClientToScreen(hwnd, c.byref(origin))
        inset = 0
    area, pos = hit(17)
    assert area == 20, f"Expected HTCLOSE, got {area}"
    user.SendMessageW(hwnd, 0xa1, area, pos)
    user.SendMessageW(hwnd, 0xa2, area, pos)
    assert process.wait(timeout=7) == 0
    print("Caption close passed")
finally:
    if process.poll() is None:
        process.terminate()
        process.wait(timeout=5)
