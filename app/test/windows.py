"""Runs the built app on Windows with a stand-in game and a stand-in Claude."""
import ctypes
import os
import subprocess
import sys
import tempfile
import time
from ctypes import wintypes



def checksum(data):
    h = 7
    for b in data:
        h = (h * 31 + b) % 65521
    return "%04x" % h


u, g = ctypes.WinDLL("user32"), ctypes.WinDLL("gdi32")
for name in ("FindWindowW", "GetForegroundWindow", "GetDC"):
    getattr(u, name).restype = ctypes.c_void_p
g.GetPixel.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
u.SetProcessDPIAware()
work = tempfile.mkdtemp()
log = os.path.join(work, "asked.txt")
with open(os.path.join(work, "claude.py"), "w") as f:
    f.write('''import json, sys, time
if sys.argv[1] == "auth":
    print('{"loggedIn": true}')
    sys.exit()
sys.stdin.reconfigure(encoding="utf-8")
body = sys.stdin.read()
open(%r, "a").write(sys.argv[sys.argv.index("--model") + 1] + "\\n")
open(%r, "a", encoding="utf-8").write(body + "\\n=====\\n")
say = lambda **v: print(json.dumps(v), flush=True)
last = body.rsplit("New message", 1)[-1]
time.sleep(1.2 if "level?" in last else 6 if "slow" in last else 0)
answer = "This is one of many words in a long answer. " * 60 if "long" in last else "VERDICT | Ret | UPGRADE | It is better.\\nVERDICT | Prot | SKIP | No shield." if "Linked item" in body else "Western Plaguelands."
say(type="stream_event", event={"type": "message_start"})
for i in range(0, len(answer), 12):
    say(type="stream_event", event={"type": "content_block_delta", "delta": {"type": "text_delta", "text": answer[i:i + 12]}})
    time.sleep(0.05)
say(type="result", is_error=False, result=answer)
''' % (os.path.join(work, "models.txt"), log))
with open(os.path.join(work, "claude.cmd"), "w") as f:
    f.write('@"%s" "%s" %%*\n' % (sys.executable, os.path.join(work, "claude.py")))

GAME = '''import tkinter
r = tkinter.Tk(); r.title("World of Warcraft"); r.geometry("1000x700+10+10"); r.configure(bg="#406040")
r.bind("<Key>", lambda e: open(%r, "a").write(e.char)); r.mainloop()''' % os.path.join(work, "game-keys.txt")


def asked():
    try:
        with open(log, encoding="utf-8") as f:
            return f.read().split("\n=====\n")[:-1]
    except OSError:
        return []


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


def front(title):
    return window(title) and u.GetForegroundWindow() == window(title)


def shown():
    h = window("Ask Claude overlay")
    return bool(h) and bool(u.IsWindowVisible(ctypes.c_void_p(h)))


def box():
    r = wintypes.RECT()
    u.GetWindowRect(ctypes.c_void_p(window("Ask Claude overlay")), ctypes.byref(r))
    return r


def drawn():
    """Whether the dark panel is really on screen inside the popup's window."""
    r, dc = box(), u.GetDC(None)
    c = g.GetPixel(dc, r.left + 30, r.top + 60)
    u.ReleaseDC(None, ctypes.c_void_p(dc))
    return shown() and max(c & 255, c >> 8 & 255, c >> 16 & 255) < 60


def copy(text):
    """Something else on this machine can have the clipboard open for a moment, so it gets a second and third try."""
    for attempt in range(3):
        done = subprocess.run(["powershell", "-NoProfile", "-Command", "Set-Clipboard -Value $env:CLIP -ErrorAction Stop"],
                              env=dict(os.environ, CLIP=text), capture_output=True)
        if done.returncode == 0:
            return
        print("info  copying failed, try", attempt + 1)
    raise SystemExit("FAILED: the clipboard can't be used: %r" % done.stderr[-300:])


def block(qid, body):
    data = body.encode("utf-8")
    return "[[WOWASK:v1:%d:%d:%s]]\r\n%s\r\n[[/WOWASK]]" % (qid, len(data), checksum(data), body.replace("\n", "\r\n"))


def press(*keys):
    for k in keys:
        u.keybd_event(k, 0, 0, 0)
    for k in reversed(keys):
        u.keybd_event(k, 0, 2, 0)


def click(x, y):
    u.SetCursorPos(x, y)
    time.sleep(0.1)
    u.mouse_event(2, 0, 0, 0, 0), u.mouse_event(4, 0, 0, 0, 0)


u.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 0)  # this machine has animations off, people have them on
env = dict(os.environ, PATH=work + os.pathsep + os.environ["PATH"], LOCALAPPDATA=work)
copy("nothing yet")
app = subprocess.Popen([sys.argv[1], "--hidden"], env=env)
wait("the app starts", lambda: window("Ask Claude overlay"), 40)
time.sleep(4)
assert not shown(), "the popup was showing at the start"
assert not window("Ask Claude"), "the settings opened by themselves"
again = subprocess.Popen([sys.argv[1]], env=env)
assert again.wait(20) == 0 and app.poll() is None, "a second copy should close itself"
wait("starting it again opens the settings", lambda: window("Ask Claude"))
time.sleep(3)
u.PostMessageW(ctypes.c_void_p(window("Ask Claude")), 0x10, 0, 0)  # close
wait("the settings close", lambda: not window("Ask Claude"))
assert app.poll() is None, "closing the settings ended the app"
game = subprocess.Popen([sys.executable, "-c", GAME])
wait("the game opens", lambda: window("World of Warcraft"))
time.sleep(1)
click(300, 600)
wait("the game is in front", lambda: front("World of Warcraft"))
print("ok    starts hidden, and only once")

copy("my bank account")
time.sleep(1.5)
assert not shown() and not asked(), "unmarked text was used"
click(300, 600)
item = "Options: model=opus effort=high\nQuestion: [Flame Wrath] Is this an upgrade for any of my equipment sets? \u00e9\n\n" \
       "Linked item (ID 1):\nFlame Wrath\nRequires Level 51\n\nCharacter: level 54 Human Paladin\nZone: Blackrock Depths"
began = time.time()
copy(block(1, item))
wait("the popup is drawn", drawn)
print("ok    popup drawn %.1f s after copying (PowerShell included)" % (time.time() - began))
wait("Claude is asked", asked)
assert asked()[0] == item.split("\n", 1)[1], repr(asked()[0][:200])
assert front("World of Warcraft"), "the popup took the keyboard from the game"
press(0x57)
time.sleep(0.5)
assert open(os.path.join(work, "game-keys.txt")).read().lower() == "w", "typing did not reach the game"
time.sleep(2.5)
tall = box().bottom - box().top
print("ok    asks once, the game keeps the keyboard; popup is", box().right - box().left, "x", tall)

click(box().left + 150, box().bottom - 62)
wait("clicking lets you type", lambda: front("Ask Claude overlay"))
time.sleep(0.4)
press(0x48), press(0x49), press(0x0D)
wait("the typed question is asked", lambda: len(asked()) == 2)
assert "New message:\nQuestion: hi" in asked()[1] and "You answered: VERDICT" in asked()[1], repr(asked()[1][-300:])
time.sleep(1.5)
assert box().bottom - box().top > tall, "the popup did not grow"
press(0x1B)
wait("Esc hides it", lambda: not shown(), 3)
wait("and goes back to the game", lambda: front("World of Warcraft"), 3)
print("ok    follow-up, growing, Esc")

press(0x11, 0x10, 0x20)
wait("the shortcut shows it", drawn, 5)
wait("ready to type", lambda: front("Ask Claude overlay"), 3)
time.sleep(0.4)
press(0x59), press(0x0D)
wait("a question typed after the shortcut", lambda: len(asked()) == 3)
time.sleep(2)
press(0x11, 0x10, 0x20)
wait("the shortcut hides it", lambda: not shown(), 3)
wait("back to the game again", lambda: front("World of Warcraft"), 3)
print("ok    shortcut")

os.makedirs(os.path.join(work, "AskClaude"), exist_ok=True)
with open(os.path.join(work, "AskClaude", "settings.json"), "w") as f:
    f.write('{"model": "haiku"}')
copy(block(2, "Options: model=opus effort=high\nQuestion: Where should I level?\n\nCharacter: level 54 Human Paladin"))
click(300, 600)
wait("a question copied later", lambda: len(asked()) == 4)
copy(block(3, "Question: Is it far?\n\nCharacter: level 54 Human Paladin"))
click(300, 600)
wait("one copied while Claude is busy", lambda: len(asked()) == 5)
with open(os.path.join(work, "models.txt")) as f:
    used = f.read().split()
assert used == ["sonnet", "sonnet", "sonnet", "haiku", "haiku"], used
print("ok    the app's model is used, not an older addon's")
wait("it hides by itself", lambda: not shown(), 30)
print("ok    hides by itself")

exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "by_hand.py"), encoding="utf-8").read())

names = "Get-Process | Where-Object { $_.ProcessName -eq 'ask-claude' }"
out = subprocess.run(["powershell", "-NoProfile", "-Command", "$a = %s; $c = ($a | Measure-Object CPU -Sum).Sum; "
                      "Start-Sleep 10; $a = %s; 'memory {0:n0} MB ({2:n0} in use while hidden), idle CPU {1:n2}%% of one core' -f "
                      "(($a | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB), "
                      "((($a | Measure-Object CPU -Sum).Sum - $c) * 10), (($a | Measure-Object WorkingSet64 -Sum).Sum / 1MB)" % (names, names)], capture_output=True, text=True)
print("info ", out.stdout.strip() or out.stderr[-300:])
print("info  size of the program: %.1f MB" % (os.path.getsize(sys.argv[1]) / 1e6))
app.kill(), game.kill()
