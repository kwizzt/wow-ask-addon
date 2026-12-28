# Part of windows.py: uses the popup and the settings with the mouse and the keyboard, and finds and presses
# things the way a screen reader does.
import json
import winreg
import uiautomation as auto
from _ctypes import COMError

auto.SetGlobalSearchTimeout(5)
u.VkKeyScanW.restype = ctypes.c_short
HUB, TRAY = "Sagestone hub", 0x8002
OVERLAY = "Sagestone overlay"


def handle(title):
    return ctypes.c_void_p(window(title))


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
    if title == "Sagestone":  # what is further down has to be scrolled to first, as anyone would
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


def type_in(text):
    for ch in text:
        code = u.VkKeyScanW(ord(ch))
        press(*([0x10] if code & 0x100 else []), code & 0xFF)
        time.sleep(0.01)


def clip():
    return subprocess.run(["powershell", "-NoProfile", "-Command", "Get-Clipboard -Raw"], capture_output=True, text=True).stdout.rstrip("\r\n")


def saved():
    with open(os.path.join(work, "Sagestone", "settings.json")) as f:
        return json.load(f)


def models():
    with open(os.path.join(work, "models.txt")) as f:
        return f.read().split()


def color(x, y):
    dc = u.GetDC(None)
    c = g.GetPixel(dc, x, y)
    u.ReleaseDC(None, ctypes.c_void_p(dc))
    return c & 255, c >> 8 & 255, c >> 16 & 255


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


def cpu():
    t = [ctypes.c_uint64() for _ in range(4)]
    ctypes.windll.kernel32.GetProcessTimes(ctypes.c_void_p(int(app._handle)), *map(ctypes.byref, t))
    return (t[2].value + t[3].value) / 1e7


def picture(name):
    from PIL import ImageGrab
    os.makedirs("dist/shots", exist_ok=True)
    ImageGrab.grab().save("dist/shots/%s.png" % name)


def summon():
    press(0x11, 0x10, 0x20)
    wait("the popup is summoned", drawn, 5)
    wait("ready to type", lambda: front(OVERLAY), 3)
    time.sleep(0.4)


# ---- the popup ----
summon()
hit(OVERLAY, "New chat")
found = names_in(OVERLAY)
assert all(w in found for w in ("Sagestone", "Sonnet, medium", "New chat", "Close", "Your question", "Send")), found
b = box()
assert color(b.left + 1, b.top + 1)[1] > 80, "the game shows through at the round corners, not %r" % (color(b.left + 1, b.top + 1),)
assert b.right - b.left == 412, "the popup is %d wide, with something invisible beside it" % (b.right - b.left)
print("ok    a screen reader finds everything in the popup")

count = len(asked())
type_in("slow one?")
assert part(OVERLAY, "Your question").GetValuePattern().Value == "slow one?", "the field says what is in it"
press(0x0D)
wait("the slow question is asked", lambda: len(asked()) == count + 1)
time.sleep(0.5)
before, began = cpu(), time.time()
time.sleep(4)
print("info  CPU while thinking %.1f%% of one core" % ((cpu() - before) / (time.time() - began) * 100))
assert "Thinking" in names_in(OVERLAY)
picture("thinking")
wait("it is answered", lambda: "Western Plaguelands." in names_in(OVERLAY))
time.sleep(0.5)

heights = set()
press(0x11, 0x41)
type_in("a long one")
press(0x0D)
before, began = cpu(), time.time()
while time.time() - began < 6:
    heights.add(box().bottom - box().top)
print("info  CPU while a long answer flows in %.1f%% of one core, grew in %d steps" % ((cpu() - before) / (time.time() - began) * 100, len(heights)))
wait("the long answer", lambda: "Answering" not in names_in(OVERLAY), 30)
time.sleep(1)
picture("long")
b = box()


def thumb():
    ys = [y for y in range(b.top + 47, b.bottom - 67) if max(abs(p - q) for p, q in zip(color(b.left + 407, y), (0x57, 0x52, 0x5F))) < 8]
    return ys[0] if ys else None


low = thumb()
assert low, "there is no scrollbar"
u.SetCursorPos(b.left + 200, b.top + 200)
time.sleep(0.2)
wheel(3)
assert thumb() < low - 20, "the wheel does not scroll (%s, %s)" % (low, thumb())
drag(b.left + 407, thumb() + 4, b.left + 407, b.bottom - 32)
assert abs(thumb() - low) < 12, "the scrollbar can't be dragged (%s, %s)" % (low, thumb())
print("ok    long answers scroll")

click(b.left + 76, b.top + 184)
time.sleep(0.2)
press(0x11, 0x41), press(0x11, 0x43)
time.sleep(0.5)
assert clip().startswith("Western Plaguelands.") and clip().endswith("in a long answer."), repr(clip()[:80])
x, y = b.left + 17 + 12, b.top + 184
u.SetCursorPos(x, y)
time.sleep(0.6)
for _ in range(2):
    u.mouse_event(2, 0, 0, 0, 0), u.mouse_event(4, 0, 0, 0, 0)
press(0x11, 0x43)
time.sleep(0.5)
assert clip() in "This is one of many words in a long answer." and " " not in clip() and clip(), repr(clip())
copy("pasted\nwords")
count = len(asked())
hit(OVERLAY, "Your question")
press(0x11, 0x41), press(0x11, 0x56), type_in("!"), press(0x0D)
wait("what was pasted is asked", lambda: len(asked()) == count + 1)
assert "New message:\nQuestion: pasted words!" in asked()[-1], repr(asked()[-1][-200:])
print("ok    copy and paste")
time.sleep(1.5)

hit(OVERLAY, "Sonnet, medium")
picture("menu")
hit(OVERLAY, "Opus")
assert part(OVERLAY, "Opus", "RadioButtonControl").GetSelectionItemPattern().IsSelected, "Opus is not chosen"
assert saved()["model"] == "opus"
hit(OVERLAY, "Ask again")
wait("it is asked again", lambda: len(asked()) == count + 2)
time.sleep(1.5)
assert models()[-1] == "opus" and "You answered: Western Plaguelands.\n\nNew message:\nQuestion: pasted words!" not in asked()[-1], repr(asked()[-1][-300:])
assert names_in(OVERLAY).count("pasted words!") == 1
print("ok    picking a model and asking again")

b = box()
drag(b.left + 46, b.top + 24, b.left - 204, b.top + 79)
moved = box()
assert (moved.left - b.left, moved.top - b.top) == (-250, 55), "moved by %d, %d" % (moved.left - b.left, moved.top - b.top)
hit(OVERLAY, "Close")
wait("it closes", lambda: not shown(), 3)
wait("and goes back to the game", lambda: front("World of Warcraft"), 3)
assert saved()["spot"] == [moved.left, moved.top], saved()
summon()
assert (box().left, box().top) == (moved.left, moved.top), "it did not come back to its place"
press(0x1B)
wait("Esc hides it again", lambda: not shown(), 3)
print("ok    dragged, and stays there")

# ---- the same question again, and past chats ----
ring = "Question: [Old Ring] What is this item?\n\nLinked item (ID 7):\nOld Ring\n\nCharacter: level 54 Human Paladin\nZone: %s\nEquipped gear: %s"
answered = lambda: "It is better." in names_in(OVERLAY) and not any(w in names_in(OVERLAY) for w in ("Thinking", "Answering"))
count = len(asked())
copy(block(90, ring % ("Westfall", "Old Helm")))
wait("a new question is asked", lambda: len(asked()) == count + 1)
wait("and answered", answered)
assert "Saved answer" not in names_in(OVERLAY)
copy(block(91, ring % ("Duskwood", "Old Helm")))
wait("the same one gets its saved answer", lambda: "Saved answer, " in names_in(OVERLAY))
time.sleep(0.6)
assert len(asked()) == count + 1, "Claude was asked again"
picture("saved answer")
copy(block(92, ring % ("Duskwood", "New Helm")))
wait("new gear needs a new answer", lambda: len(asked()) == count + 2)
wait("which comes", answered)
time.sleep(0.6)
hit(OVERLAY, "Past chats")
wait("the past chats are listed", lambda: "Delete all" in names_in(OVERLAY), 5)
time.sleep(0.4)
assert "slow one?, " in names_in(OVERLAY), names_in(OVERLAY)
picture("past chats")
hit(OVERLAY, "slow one?*")
wait("one opens", lambda: "Western Plaguelands." in names_in(OVERLAY) and "Delete all" not in names_in(OVERLAY), 5)
hit(OVERLAY, "Your question")
type_in("go on")
press(0x0D)
wait("and goes on", lambda: len(asked()) == count + 3)
assert "Question: slow one?" in asked()[-1] and "Old Ring" not in asked()[-1], repr(asked()[-1])
wait("with an answer", lambda: names_in(OVERLAY).endswith("Send") or "Thinking" not in names_in(OVERLAY))
time.sleep(1.5)
press(0x1B)
wait("Esc hides it after that", lambda: not shown(), 3)
print("ok    saved answers and past chats")

# ---- the settings ----
u.PostMessageW(handle(HUB), TRAY, 0, 0x400)  # a click on the icon by the clock
wait("the settings open from the icon", lambda: window("Sagestone"))
time.sleep(1.5)
picture("settings")
found = names_in("Sagestone")
for words in ("Signed in, using your plan", "WoW addon", "Opus", "Medium", "Ctrl+Shift+Space", "Show it", "Reset place", "Pause", "Start with Windows", "GitHub"):
    assert words in found, "%r is missing: %s" % (words, found)


def at_startup():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run") as key:
            return winreg.QueryValueEx(key, "Sagestone")[0]
    except OSError:
        return None


was = at_startup()
hit("Sagestone", "Start with Windows")
assert bool(at_startup()) != bool(was), "nothing changed at startup"
part("Sagestone", "Start with Windows").GetTogglePattern().Toggle()  # as a screen reader presses it
time.sleep(0.5)
assert bool(at_startup()) == bool(was), "a screen reader can't press it"

hit("Sagestone", "Pause")
count = len(asked())
copy(block(50, "Question: paused?\n\nCharacter: level 54 Human Paladin"))
time.sleep(1.5)
assert len(asked()) == count and not shown(), "it answered while paused"
hit("Sagestone", "Pause")

hit("Sagestone", "Reset place")
assert saved()["spot"] is None and "Reset place" not in names_in("Sagestone")
hit("Sagestone", "Sonnet")
hit("Sagestone", "Low")
assert (saved()["model"], saved()["effort"]) == ("sonnet", "low"), saved()

hit("Sagestone", "Ctrl+Shift+Space")
assert "Press keys..." in names_in("Sagestone")
press(0x10, 0x51)  # Shift+Q is not enough
time.sleep(0.5)
assert "Use Ctrl or Alt with another key." in names_in("Sagestone"), names_in("Sagestone")
hit("Sagestone", "Ctrl+Shift+Space")
press(0x11, 0x12, 0x78)
time.sleep(0.5)
assert "Ctrl+Alt+F9" in names_in("Sagestone") and saved()["keys"] == [3, 0x78], saved()
press(0x11, 0x12, 0x78)
wait("the new keys show the popup", drawn, 5)
time.sleep(0.5)
assert "Sonnet, low" in names_in(OVERLAY)
press(0x11, 0x12, 0x78)
wait("and hide it", lambda: not shown(), 3)
u.SetForegroundWindow(handle("Sagestone"))
time.sleep(0.5)

# every theme: the popup changes its clothes in place, and still works
u.SetWindowPos(handle("Sagestone"), None, 0, 0, 0, 0, 0x15)  # to the left, or the popup covers some of the themes
time.sleep(0.5)
hit("Sagestone", "Show it")
wait("the popup shows for trying themes", shown, 5)
time.sleep(0.6)
place, plain = part(OVERLAY, "Close").BoundingRectangle, box()
for number, theme in enumerate(("Gilded", "Parchment", "Arcane", "Forge", "Midnight"), 71):
    hit("Sagestone", theme + " theme")
    time.sleep(0.4)
    assert saved()["theme"] == theme.lower(), "%s at %s, popup at %s: %s" % (theme, middle(part("Sagestone", theme + " theme")), box(), saved())
    now = part(OVERLAY, "Close").BoundingRectangle
    assert shown() and (now.left, now.top) == (place.left, place.top), "%s moved the popup: %s, %s" % (theme, now, place)
    x, y = middle(part(OVERLAY, "Close"))
    print("info  %s: %r" % (theme, color(x - 60, y - 12)))
    copy(block(number, "Question: %s?\n\nLinked item (ID 9):\nTooth of Eranikus\n(37.1 damage per second)\nRequires Level 51\n\nCharacter: level 54 Human Paladin" % theme))
    wait(theme + " shows an answer", lambda: "It is better." in names_in(OVERLAY) and "Thinking" not in names_in(OVERLAY), 15)
    time.sleep(1)
    picture("theme " + theme)
    count = len(asked())
    hit(OVERLAY, "Your question")
    type_in("and %s" % theme.lower())
    press(0x0D)
    wait("a question typed in " + theme, lambda: len(asked()) == count + 1, 8)
    time.sleep(0.5)
    wait("its answer", lambda: not any(w in names_in(OVERLAY) for w in ("Thinking", "Answering")), 8)
    assert names_in(OVERLAY).count("It is better.") == 2, names_in(OVERLAY)  # the stand-in says that again
    time.sleep(0.6)
    hit(OVERLAY, "New chat")
    if theme == "Forge":  # its frame starts further out, but it has to follow the mouse and come back just the same
        x, y = middle(part(OVERLAY, "Close"))
        drag(x - 330, y, x - 410, y + 60)
        now = part(OVERLAY, "Close").BoundingRectangle
        assert (now.left, now.top) == (place.left - 80, place.top + 60), "dragged to %s from %s" % (now, place)
        hit(OVERLAY, "Close")
        wait("it closes in Forge", lambda: not shown(), 3)
        assert saved()["spot"] == [plain.left - 80, plain.top + 60], "%s, not %s" % (saved()["spot"], (plain.left - 80, plain.top + 60))
        press(0x11, 0x12, 0x78)
        wait("it opens again in Forge", shown, 5)
        time.sleep(0.6)
        again = part(OVERLAY, "Close").BoundingRectangle
        assert (again.left, again.top) == (now.left, now.top), "it came back at %s, not %s" % (again, now)
        hit("Sagestone", "Reset place")
        hit(OVERLAY, "Close")
        wait("it closes once more", lambda: not shown(), 3)
        press(0x11, 0x12, 0x78)
        wait("and opens at its usual place", shown, 5)
        time.sleep(0.6)
b = box()
assert (b.left, b.top) == (plain.left, plain.top), "it did not come back to its place"
hit(OVERLAY, "Close")
wait("the popup closes after the themes", lambda: not shown(), 3)
print("ok    every theme")
u.SetForegroundWindow(handle("Sagestone"))
time.sleep(0.5)

hit("Sagestone", "Test")
wait("Claude is tried out", lambda: "Works. Claude answered." in names_in("Sagestone"), 20)

s = wintypes.RECT()
u.SetWindowPos(handle("Sagestone"), None, 0, 0, 200, 470, 0x16)
time.sleep(0.5)
u.GetClientRect(handle("Sagestone"), ctypes.byref(s))
assert s.right >= 419, "it can be made too narrow: %d" % s.right
u.GetWindowRect(handle("Sagestone"), ctypes.byref(s))
u.SetCursorPos((s.left + s.right) // 2, s.top + 300)
wheel(-20)
time.sleep(0.5)
assert all(w in names_in("Sagestone") for w in ("Stable", "Beta", "Open", "Move")), names_in("Sagestone")
part("Sagestone", "Installed in: C:*")
picture("settings end")
hit("Sagestone", "Choose")
wait("the versions are listed", lambda: any(w in names_in("Sagestone") for w in ("0.17.0", "Couldn't reach")), 30)
time.sleep(0.4)
print("info  versions:", "0.17.0" in names_in("Sagestone"))
picture("versions")
if "Hide" in names_in("Sagestone"):
    hit("Sagestone", "Hide")
hit("Sagestone", "Check for updates")
wait("it looks for updates", lambda: any(w in names_in("Sagestone") for w in ("newest version", "Couldn't reach")), 30)
picture("settings small")
for _ in range(3):
    press(0x09)
    time.sleep(0.1)
picture("settings by keyboard")
u.PostMessageW(handle("Sagestone"), 0x10, 0, 0)
wait("the settings close again", lambda: not window("Sagestone"))
assert app.poll() is None
print("ok    every setting")

# ---- things that are easy to miss ----


class Icon(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("window", wintypes.HWND), ("id", wintypes.UINT), ("guid", ctypes.c_byte * 16)]


class Notify(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("window", wintypes.HWND), ("id", wintypes.UINT), ("rest", ctypes.c_byte * (976 - 20))]


def icon_there():
    r = wintypes.RECT()
    return ctypes.windll.shell32.Shell_NotifyIconGetRect(ctypes.byref(Icon(ctypes.sizeof(Icon), handle(HUB).value, 1)), ctypes.byref(r)) == 0


if icon_there():
    gone = Notify(976, handle(HUB).value, 1)
    ctypes.windll.shell32.Shell_NotifyIconW(2, ctypes.byref(gone))
    time.sleep(0.5)
    assert not icon_there()
    u.PostMessageW(handle(HUB), u.RegisterWindowMessageW("TaskbarCreated"), 0, 0)
    wait("the icon comes back when the taskbar restarts", icon_there, 5)
    print("ok    the icon by the clock comes back")
else:
    print("info  this machine shows no icons by the clock, so that wasn't tried")

u.PostMessageW(handle(HUB), TRAY, 0, 0x400)
wait("the settings open once more", lambda: window("Sagestone"))
time.sleep(1)
hit("Sagestone", "Ctrl+Alt+F9")
assert "Press keys..." in names_in("Sagestone")
u.PostMessageW(handle("Sagestone"), 0x10, 0, 0)
wait("the settings close while choosing keys", lambda: not window("Sagestone"))
time.sleep(0.3)
press(0x11, 0x12, 0x78)
wait("the old keys work again", drawn, 5)
time.sleep(0.4)
press(0x11, 0x12, 0x78)
wait("and hide the popup", lambda: not shown(), 3)
print("ok    closing the settings while choosing keys")

click(300, 600)
count = len(asked())
u.PostMessageW(handle(HUB), TRAY, 300 | 300 << 16, 0x7B)  # a right click on the icon
wait("the icon's menu opens", lambda: u.FindWindowW("#32768", None), 5)
picture("menu of the icon")
copy(block(60, "Question: while the menu is open?\n\nCharacter: level 54 Human Paladin"))
wait("a question doesn't wait for the menu", lambda: len(asked()) == count + 1, 8)
wait("nor does its answer", lambda: "Western Plaguelands." in names_in(OVERLAY), 8)
print("ok    answers while the icon's menu is open")
u.PostMessageW(handle(HUB), 0x1F, 0, 0)  # closes the menu
time.sleep(0.5)
click(300, 600)
wait("it hides by itself again", lambda: not shown(), 30)
assert app.poll() is None
