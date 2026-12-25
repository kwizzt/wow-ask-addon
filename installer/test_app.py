"""Checks the app against the real Windows clipboard, with a stand-in for Claude."""
import ctypes
import os
import subprocess
import sys
import time

sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import ask_claude as a
import customtkinter

a.SETTINGS = os.path.join(os.environ["TEMP"], "ask-test.json")
a.find_update = lambda: None
assert a.claude_state() == "missing", a.claude_state()
a.install_claude()
assert a.claude_state() == "signed out", a.claude_state()
print("Claude Code install and sign-in check: ok")
a.claude_state = lambda: "ready"
asked, picked = [], []
a.ask = lambda body, history, *choice: asked.append(body) or picked.append(choice) or (
    "VERDICT | Ret | UPGRADE | It is 50% better.\nVERDICT | Prot | SKIP | No shield." if "Linked" in body else "Yes.")
root = customtkinter.CTk()
faults = []
root.report_callback_exception = lambda *e: faults.append(e)
app = a.App(root)


def pump(seconds):
    end = time.time() + seconds
    while time.time() < end:
        root.update()
        time.sleep(0.02)


def copy(text):  # from another program, as WoW would
    subprocess.run(["powershell", "-NoProfile", "-Command", "Set-Clipboard -Value $env:CLIP"],
                   env=dict(os.environ, CLIP=text), check=True)


def block(body, qid):
    data = body.encode("utf-8")
    return "[[WOWASK:v1:%s:%d:%s]]\r\n%s\r\n[[/WOWASK]]" % (qid, len(data), a.checksum(data), body.replace("\n", "\r\n"))


pump(1)
copy("my bank account")
pump(1)
assert not asked, "unmarked text was used"
copy(block("Question: D\u00e9j\u00e0 vu?\n\nLinked item (ID 1):\nFlame Wrath\nRequires Level 51", 1))
pump(3)
assert len(asked) == 1, "marked text was missed"
assert "WOWASK" in root.clipboard_get(), "the answer replaced what was copied"
assert app.popup.shown, "no popup for a copied question"
app.copy_last()
assert "Ret: Upgrade. It is 50% better." in root.clipboard_get(), root.clipboard_get()
app.popup.hide()
app.paused.set(True)
copy(block("Question: paused", 2))
pump(1)
app.paused.set(False)
pump(1)
assert len(asked) == 1, "pause did not work"
app.theme.set("Dark")
app.remember()
root.geometry("+40+40")
root.attributes("-topmost", True)
pump(1.5)
os.makedirs("dist", exist_ok=True)
subprocess.run(["powershell", "-NoProfile", "-Command", """
Add-Type -AssemblyName System.Drawing
$b = New-Object Drawing.Bitmap 620, 760
[Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size)
$b.Save("$PWD\\dist\\window.png")"""], env={k: v for k, v in os.environ.items() if k != "PSMODULEPATH"})
app.entry.insert(0, "and for level 60?")
app.ask_typed()
pump(1)
assert len(asked) == 2 and len(app.history) == 2, "follow-up failed"
copy(block("Options: model=opus effort=high\nQuestion: which one?", 3))
pump(3)
assert asked[-1] == "Question: which one?" and picked[-1] == ("opus", "high"), (asked[-1], picked[-1])
assert picked[0] == (app.model.get(), app.effort.get()), picked[0]
for page in ("settings", "setup", "chat"):
    app.show_page(page)
    pump(0.3)
assert not faults, faults
print("clipboard round trip, unmarked text and pause: ok")

# Watch the game: a stand-in game window shows the code, and nothing is copied.
import ctypes.wintypes
user = ctypes.WinDLL("user32")
question = "Question: Is this an upgrade for any of my equipment sets? \u00e9\n\nLinked item (ID 1):\nFlame Wrath\n" + "Strength 9\n" * 300
question = question.strip()
with open("dist/code.txt", "w", encoding="utf-8", newline="") as f:
    f.write(block(question, 77).replace("\r", ""))
root.attributes("-topmost", False)
before, stamp = len(asked), app.clip.stamp()


def play():
    """Open the stand-in game, bring it to the front and have it show the code."""
    if os.path.exists("dist/go"):
        os.remove("dist/go")
    here = os.path.dirname(os.path.abspath(__file__))
    process = subprocess.Popen([sys.executable, os.path.join(here, "fake_game.py"), sys.argv[1], "dist/code.txt"])
    for _ in range(40):
        pump(0.5)
        window = user.FindWindowW(None, "World of Warcraft")
        if window and user.IsWindowVisible(window):
            root.focus_force()  # only the front program may bring another one forward
            pump(0.3)
            user.SetForegroundWindow(window)
            pump(0.5)
            if app.screen.in_front():
                open("dist/go", "w").close()
                return process, window
    raise AssertionError("the stand-in game never came to the front")


game, _ = play()
pump(3)
assert len(asked) == before, "watched the game while the setting was off"
game.kill()
game.wait()
app.watch.set(True)
app.watched()
game, handle = play()
pump(6)
start = time.perf_counter()
for _ in range(50):
    app.screen.grab(handle, 1)
print("one look at the game: %.2f ms" % ((time.perf_counter() - start) * 20))
if len(asked) == before:
    print("missed:", app.screen.in_front(), app.screen.corner(handle), app.screen.grab(handle, 1)[:12], app.spotted.qsize())
assert len(asked) == before + 1 and asked[-1] == question, "code on screen was missed"
assert app.popup and app.popup.shown, "no popup"
assert app.popup.alpha == 1.0, "the popup did not finish fading in"
assert app.screen.in_front(), "the popup took the keyboard from the game"
assert app.clip.stamp() == stamp, "the clipboard was changed"
subprocess.run(["powershell", "-NoProfile", "-Command", """
Add-Type -AssemblyName System.Drawing
$b = New-Object Drawing.Bitmap 1024, 768
[Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size)
$b.Save("$PWD\\dist\\popup.png")"""], env={k: v for k, v in os.environ.items() if k != "PSMODULEPATH"})
app.popup.click(None)
app.popup.entry.insert(0, "and at 60?")
app.popup.send()
pump(1)
assert asked[-1] == "Question: and at 60?" and app.popup.shown, "follow-up in the popup failed"
app.popup.close()
pump(0.5)
assert app.screen.in_front(), "closing the popup did not return to the game"


def shortcut():  # Ctrl+Shift+Space, as a person would press it
    for key, up in ((0x11, 0), (0x10, 0), (0x20, 0), (0x20, 2), (0x10, 2), (0x11, 2)):
        user.keybd_event(key, 0, up, 0)
    pump(1)


shortcut()
assert app.popup.shown and app.popup.active() and not app.screen.in_front(), "the shortcut did not open the popup"
user.keybd_event(0x48, 0, 0, 0), user.keybd_event(0x48, 0, 2, 0)  # an H, typed without clicking first
pump(0.5)
assert app.popup.entry.get().lower() == "h", repr(app.popup.entry.get())
app.popup.entry.delete(0, "end")
shortcut()
assert not app.popup.shown and app.screen.in_front(), "the shortcut did not hide the popup"
assert app.popup.win.state() == "withdrawn", "the popup is still there"
app.change_keys()
pump(0.3)
shortcut()
assert not app.popup.shown and a.keys_name(app.keys) == "Ctrl+Shift+Space", (app.popup.shown, app.keys)
pump(0.3)
assert "Shows" in app.keys_note.cget("text"), app.keys_note.cget("text")
print("shortcut: ok")
game.kill()
assert not faults, faults
print("code on screen, popup, follow-up and setting off: ok")
root.destroy()
