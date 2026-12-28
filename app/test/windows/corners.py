"""Things that are easy to miss."""
import ctypes
import time
from ctypes import wintypes

from screen import ALT, CTRL, F9, HUB, POPUP, SETTINGS, TRAY, click, close, copy, drawn, handle, hit, names_in, picture, press, shown, u, wait, window
from stand_ins import asked, block


class Icon(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("window", wintypes.HWND), ("id", wintypes.UINT), ("guid", ctypes.c_byte * 16)]


class Notify(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("window", wintypes.HWND), ("id", wintypes.UINT), ("rest", ctypes.c_byte * (976 - 20))]


def icon_there():
    r = wintypes.RECT()
    return ctypes.windll.shell32.Shell_NotifyIconGetRect(ctypes.byref(Icon(ctypes.sizeof(Icon), handle(HUB).value, 1)), ctypes.byref(r)) == 0


def the_taskbar_restarts():
    """As it does when Explorer crashed."""
    if not icon_there():
        print("info  this machine shows no icons by the clock, so that wasn't tried")
        return
    gone = Notify(976, handle(HUB).value, 1)
    ctypes.windll.shell32.Shell_NotifyIconW(2, ctypes.byref(gone))
    time.sleep(0.5)
    assert not icon_there()
    u.PostMessageW(handle(HUB), u.RegisterWindowMessageW("TaskbarCreated"), 0, 0)
    wait("the icon comes back when the taskbar restarts", icon_there, 5)
    print("ok    the icon by the clock comes back")


def closed_while_choosing_keys():
    """The old keys work again."""
    u.PostMessageW(handle(HUB), TRAY, 0, 0x400)
    wait("the settings open once more", lambda: window(SETTINGS))
    time.sleep(1)
    hit(SETTINGS, "Ctrl+Alt+F9")
    assert "Press keys..." in names_in(SETTINGS)
    close(SETTINGS)
    wait("the settings close while choosing keys", lambda: not window(SETTINGS))
    time.sleep(0.3)
    press(CTRL, ALT, F9)
    wait("the old keys work again", drawn, 5)
    time.sleep(0.4)
    press(CTRL, ALT, F9)
    wait("and hide the popup", lambda: not shown(), 3)
    print("ok    closing the settings while choosing keys")


def answers_while_the_menu_is_open(app):
    """Windows runs a loop of its own then."""
    click(300, 600)
    count = len(asked())
    u.PostMessageW(handle(HUB), TRAY, 300 | 300 << 16, 0x7B)  # a right click on the icon
    wait("the icon's menu opens", lambda: u.FindWindowW("#32768", None), 5)
    picture("menu of the icon")
    copy(block(60, "Question: while the menu is open?\n\nCharacter: level 54 Human Paladin"))
    wait("a question doesn't wait for the menu", lambda: len(asked()) == count + 1, 8)
    wait("nor does its answer", lambda: "Western Plaguelands." in names_in(POPUP), 8)
    print("ok    answers while the icon's menu is open")
    u.PostMessageW(handle(HUB), 0x1F, 0, 0)  # closes the menu
    time.sleep(0.5)
    click(300, 600)
    wait("it hides by itself again", lambda: not shown(), 30)
    assert app.poll() is None
