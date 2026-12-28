"""The settings window, used with the mouse, the keyboard and a screen reader."""
import ctypes
import time
import winreg
from ctypes import wintypes

from screen import (ALT, CTRL, ENTER, F9, HUB, POPUP, SETTINGS, SHIFT, TAB, TRAY, box, close, color, copy, drag, drawn, handle, hit, middle, names_in, part, picture,
                    press, shown, type_in, u, wait, wheel, window)
from stand_ins import asked, block, saved


def opened_from_the_icon():
    """Everything is there."""
    u.PostMessageW(handle(HUB), TRAY, 0, 0x400)  # a click on the icon by the clock
    wait("the settings open from the icon", lambda: window(SETTINGS))
    time.sleep(1.5)
    picture("settings")
    found = names_in(SETTINGS)
    for words in ("Signed in, using your plan", "WoW addon", "Opus", "Medium", "Ctrl+Shift+Space", "Show it", "Reset place", "Pause", "Start with Windows", "GitHub"):
        assert words in found, "%r is missing: %s" % (words, found)


def at_startup():
    """What Windows starts for Sagestone when you sign in, if anything."""
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run") as key:
            return winreg.QueryValueEx(key, "Sagestone")[0]
    except OSError:
        return None


def start_with_windows():
    """With the mouse, and the way a screen reader does it."""
    was = at_startup()
    hit(SETTINGS, "Start with Windows")
    assert bool(at_startup()) != bool(was), "nothing changed at startup"
    part(SETTINGS, "Start with Windows").GetTogglePattern().Toggle()  # as a screen reader presses it
    time.sleep(0.5)
    assert bool(at_startup()) == bool(was), "a screen reader can't press it"


def paused():
    """Nothing is asked."""
    hit(SETTINGS, "Pause")
    count = len(asked())
    copy(block(50, "Question: paused?\n\nCharacter: level 54 Human Paladin"))
    time.sleep(1.5)
    assert len(asked()) == count and not shown(), "it answered while paused"
    hit(SETTINGS, "Pause")


def place_model_and_effort():
    """What you pick is kept."""
    hit(SETTINGS, "Reset place")
    assert saved()["spot"] is None and "Reset place" not in names_in(SETTINGS)
    hit(SETTINGS, "Sonnet")
    hit(SETTINGS, "Low")
    assert (saved()["model"], saved()["effort"]) == ("sonnet", "low"), saved()


def another_shortcut():
    """It needs Ctrl or Alt."""
    hit(SETTINGS, "Ctrl+Shift+Space")
    assert "Press keys..." in names_in(SETTINGS)
    press(SHIFT, ord("Q"))  # Shift+Q is not enough
    time.sleep(0.5)
    assert "Use Ctrl or Alt with another key." in names_in(SETTINGS), names_in(SETTINGS)
    hit(SETTINGS, "Ctrl+Shift+Space")
    press(CTRL, ALT, F9)
    time.sleep(0.5)
    assert "Ctrl+Alt+F9" in names_in(SETTINGS) and saved()["keys"] == [3, 0x78], saved()
    press(CTRL, ALT, F9)
    wait("the new keys show the popup", drawn, 5)
    time.sleep(0.5)
    assert "Sonnet, low" in names_in(POPUP)
    press(CTRL, ALT, F9)
    wait("and hide it", lambda: not shown(), 3)
    u.SetForegroundWindow(handle(SETTINGS))
    time.sleep(0.5)


def themes():
    """The popup changes its clothes in place, and still works."""
    u.SetWindowPos(handle(SETTINGS), None, 0, 0, 0, 0, 0x15)  # to the left, or the popup covers some of the themes
    time.sleep(0.5)
    hit(SETTINGS, "Show it")
    wait("the popup shows for trying themes", shown, 5)
    time.sleep(0.6)
    place, plain = part(POPUP, "Close").BoundingRectangle, box()
    for number, theme in enumerate(("Gilded", "Parchment", "Arcane", "Forge", "Midnight"), 71):
        hit(SETTINGS, theme + " theme")
        time.sleep(0.4)
        assert saved()["theme"] == theme.lower(), "%s at %s, popup at %s: %s" % (theme, middle(part(SETTINGS, theme + " theme")), box(), saved())
        now = part(POPUP, "Close").BoundingRectangle
        assert shown() and (now.left, now.top) == (place.left, place.top), "%s moved the popup: %s, %s" % (theme, now, place)
        x, y = middle(part(POPUP, "Close"))
        print("info  %s: %r" % (theme, color(x - 60, y - 12)))
        copy(block(number, "Question: %s?\n\nLinked item (ID 9):\nTooth of Eranikus\n(37.1 damage per second)\nRequires Level 51\n\nCharacter: level 54 Human Paladin" % theme))
        wait(theme + " shows an answer", lambda: "It is better." in names_in(POPUP) and "Thinking" not in names_in(POPUP), 15)
        time.sleep(1)
        picture("theme " + theme)
        count = len(asked())
        hit(POPUP, "Your question")
        type_in("and %s" % theme.lower())
        press(ENTER)
        wait("a question typed in " + theme, lambda: len(asked()) == count + 1, 8)
        time.sleep(0.5)
        wait("its answer", lambda: not any(w in names_in(POPUP) for w in ("Thinking", "Answering")), 8)
        assert names_in(POPUP).count("It is better.") == 2, names_in(POPUP)  # the stand-in says that again
        time.sleep(0.6)
        hit(POPUP, "New chat")
        if theme == "Forge":  # its frame starts further out, but it has to follow the mouse and come back just the same
            x, y = middle(part(POPUP, "Close"))
            drag(x - 330, y, x - 410, y + 60)
            now = part(POPUP, "Close").BoundingRectangle
            assert (now.left, now.top) == (place.left - 80, place.top + 60), "dragged to %s from %s" % (now, place)
            hit(POPUP, "Close")
            wait("it closes in Forge", lambda: not shown(), 3)
            assert saved()["spot"] == [plain.left - 80, plain.top + 60], "%s, not %s" % (saved()["spot"], (plain.left - 80, plain.top + 60))
            press(CTRL, ALT, F9)
            wait("it opens again in Forge", shown, 5)
            time.sleep(0.6)
            again = part(POPUP, "Close").BoundingRectangle
            assert (again.left, again.top) == (now.left, now.top), "it came back at %s, not %s" % (again, now)
            hit(SETTINGS, "Reset place")
            hit(POPUP, "Close")
            wait("it closes once more", lambda: not shown(), 3)
            press(CTRL, ALT, F9)
            wait("and opens at its usual place", shown, 5)
            time.sleep(0.6)
    b = box()
    assert (b.left, b.top) == (plain.left, plain.top), "it did not come back to its place"
    hit(POPUP, "Close")
    wait("the popup closes after the themes", lambda: not shown(), 3)
    print("ok    every theme")


def try_claude():
    """With the Test button."""
    u.SetForegroundWindow(handle(SETTINGS))
    time.sleep(0.5)
    hit(SETTINGS, "Test")
    wait("Claude is tried out", lambda: "Works. Claude answered." in names_in(SETTINGS), 20)


def made_small():
    """No smaller than what is in it needs, and it scrolls to its end."""
    s = wintypes.RECT()
    u.SetWindowPos(handle(SETTINGS), None, 0, 0, 200, 470, 0x16)
    time.sleep(0.5)
    u.GetClientRect(handle(SETTINGS), ctypes.byref(s))
    assert s.right >= 419, "it can be made too narrow: %d" % s.right
    u.GetWindowRect(handle(SETTINGS), ctypes.byref(s))
    u.SetCursorPos((s.left + s.right) // 2, s.top + 300)
    wheel(-20)
    time.sleep(0.5)
    assert all(w in names_in(SETTINGS) for w in ("Stable", "Beta", "Open", "Move")), names_in(SETTINGS)
    part(SETTINGS, "Installed in: C:*")
    picture("settings end")


def versions_and_updates():
    """These ask GitHub, which may not answer here."""
    hit(SETTINGS, "Choose")
    wait("the versions are listed", lambda: any(w in names_in(SETTINGS) for w in ("0.17.0", "Couldn't reach")), 30)
    time.sleep(0.4)
    print("info  versions:", "0.17.0" in names_in(SETTINGS))
    picture("versions")
    if "Hide" in names_in(SETTINGS):
        hit(SETTINGS, "Hide")
    hit(SETTINGS, "Check for updates")
    wait("it looks for updates", lambda: any(w in names_in(SETTINGS) for w in ("newest version", "Couldn't reach")), 30)
    picture("settings small")
    for _ in range(3):
        press(TAB)
        time.sleep(0.1)
    picture("settings by keyboard")


def closed(app):
    """The app goes on."""
    close(SETTINGS)
    wait("the settings close again", lambda: not window(SETTINGS))
    assert app.poll() is None
    print("ok    every setting")
