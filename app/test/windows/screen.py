"""Uses the screen, the mouse, the keyboard and the clipboard, and finds and presses things the way a screen reader does."""
import ctypes
import os
import subprocess
import time
from ctypes import wintypes

import uiautomation as auto
from _ctypes import COMError
from PIL import ImageGrab

from stand_ins import asked

POPUP, SETTINGS, GAME = "Sagestone overlay", "Sagestone", "World of Warcraft"
HUB, TRAY = "Sagestone hub", 0x8002  # the window behind the icon by the clock, and what Windows tells it about the icon
CTRL, SHIFT, ALT, ENTER, ESC, TAB, SPACE, F9 = 0x11, 0x10, 0x12, 0x0D, 0x1B, 0x09, 0x20, 0x78
SHORTCUT = CTRL, SHIFT, SPACE

u, g = ctypes.WinDLL("user32"), ctypes.WinDLL("gdi32")
for name in ("FindWindowW", "GetForegroundWindow", "GetDC"):
    getattr(u, name).restype = ctypes.c_void_p
g.GetPixel.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
u.VkKeyScanW.restype = ctypes.c_short
u.SetProcessDPIAware()
auto.SetGlobalSearchTimeout(5)


def wait(what, check, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        if check():
            return
        time.sleep(0.05)
    front = ctypes.create_unicode_buffer(99)
    u.GetWindowTextW(ctypes.c_void_p(u.GetForegroundWindow()), front, 99)
    raise SystemExit("FAILED: %s (in front: %r, asked: %d)" % (what, front.value, len(asked())))


def window(title):
    return u.FindWindowW(None, title)


def handle(title):
    return ctypes.c_void_p(window(title))


def close(title):
    u.PostMessageW(handle(title), 0x10, 0, 0)


def front(title):
    return window(title) and u.GetForegroundWindow() == window(title)


def shown():
    h = window(POPUP)
    return bool(h) and bool(u.IsWindowVisible(ctypes.c_void_p(h)))


def box():
    r = wintypes.RECT()
    u.GetWindowRect(ctypes.c_void_p(window(POPUP)), ctypes.byref(r))
    return r


def drawn():
    """Whether the dark panel is really on screen inside the popup's window."""
    r, dc = box(), u.GetDC(None)
    c = g.GetPixel(dc, r.left + 6, r.top + 44)
    u.ReleaseDC(None, ctypes.c_void_p(dc))
    return shown() and max(c & 255, c >> 8 & 255, c >> 16 & 255) < 60


def color(x, y):
    dc = u.GetDC(None)
    c = g.GetPixel(dc, x, y)
    u.ReleaseDC(None, ctypes.c_void_p(dc))
    return c & 255, c >> 8 & 255, c >> 16 & 255


def press(*keys):
    for k in keys:
        u.keybd_event(k, 0, 0, 0)
    for k in reversed(keys):
        u.keybd_event(k, 0, 2, 0)


def click(x, y):
    u.SetCursorPos(x, y)
    time.sleep(0.1)
    u.mouse_event(2, 0, 0, 0, 0), u.mouse_event(4, 0, 0, 0, 0)


def drag(x1, y1, x2, y2):
    u.SetCursorPos(x1, y1)
    time.sleep(0.1)
    u.mouse_event(2, 0, 0, 0, 0)
    for i in range(1, 11):
        u.SetCursorPos(x1 + (x2 - x1) * i // 10, y1 + (y2 - y1) * i // 10)
        time.sleep(0.02)
    u.mouse_event(4, 0, 0, 0, 0)
    time.sleep(0.3)


def wheel(turns):
    u.mouse_event(0x800, 0, 0, ctypes.c_uint32(turns * 120).value, 0)
    time.sleep(0.5)


def type_in(text):
    for ch in text:
        code = u.VkKeyScanW(ord(ch))
        press(*([SHIFT] if code & 0x100 else []), code & 0xFF)
        time.sleep(0.01)


def copy(text):
    """Something else on this machine can have the clipboard open for a moment, so it gets a second and third try."""
    for attempt in range(3):
        done = subprocess.run(["powershell", "-NoProfile", "-Command", "Set-Clipboard -Value $env:CLIP -ErrorAction Stop"],
                              env=dict(os.environ, CLIP=text), capture_output=True)
        if done.returncode == 0:
            return
        print("info  copying failed, try", attempt + 1)
    raise SystemExit("FAILED: the clipboard can't be used: %r" % done.stderr[-300:])


def clip():
    return subprocess.run(["powershell", "-NoProfile", "-Command", "Get-Clipboard -Raw"], capture_output=True, text=True).stdout.rstrip("\r\n")


def parts(title):
    """Everything a screen reader finds in a window: name, value, kind, and the thing itself."""
    for attempt in range(20):
        try:
            root = auto.ControlFromHandle(window(title))
            return [(c.Name, c) for c, _ in auto.WalkControl(root, maxDepth=4)]
        except COMError:  # something went away while it was being read, as words do while an answer flows in
            time.sleep(0.1)
    raise SystemExit("FAILED: %s can't be read" % title)


def names_in(title):
    return " / ".join(n for n, _ in parts(title))


def part(title, name, kind=None):
    for n, c in parts(title):
        if (n == name or name.endswith("*") and n.startswith(name[:-1])) and (kind is None or c.ControlTypeName == kind):
            return c
    raise SystemExit("FAILED: no %r in %s: %s" % (name, title, names_in(title)))


def middle(c):
    r = c.BoundingRectangle
    return (r.left + r.right) // 2, (r.top + r.bottom) // 2


def hit(title, name, kind=None):
    if title == SETTINGS:  # what is further down has to be scrolled to first, as anyone would
        for _ in range(12):
            r = wintypes.RECT()
            u.GetWindowRect(handle(title), ctypes.byref(r))
            y = middle(part(title, name, kind))[1]
            if r.top + 45 < y < min(r.bottom - 25, u.GetSystemMetrics(1) - 60):
                break
            u.SetCursorPos((r.left + r.right) // 2, r.top + 200)
            wheel(1 if y <= r.top + 45 else -1)
    click(*middle(part(title, name, kind)))
    time.sleep(0.4)


def picture(name):
    os.makedirs("dist/shots", exist_ok=True)
    ImageGrab.grab().save("dist/shots/%s.png" % name)
