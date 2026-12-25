"""Checks the app against the real Windows clipboard, with a stand-in for Claude."""
import ctypes
import os
import subprocess
import sys
import time
import tkinter as tk

sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import ask_claude as a

a.SETTINGS = os.path.join(os.environ["TEMP"], "ask-test.json")
a.find_update = lambda: None
assert a.claude_state() == "missing", a.claude_state()
a.install_claude()
assert a.claude_state() == "signed out", a.claude_state()
print("Claude Code install and sign-in check: ok")
a.claude_state = lambda: "ready"
asked = []
a.ask = lambda body, *rest: asked.append(body) or "Yes, 50% better."
root = tk.Tk()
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
copy(block("Question: D\u00e9j\u00e0 vu?\nItem: Flame Wrath", 1))
pump(3)
assert len(asked) == 1, "marked text was missed"
reply = root.clipboard_get()
assert reply.startswith("[[WOWANS:v1:1]]") and "50% better" in reply, reply
app.paused.set(True)
copy(block("Question: paused", 2))
pump(1)
app.paused.set(False)
pump(1)
assert len(asked) == 1, "pause did not work"
print("clipboard round trip, unmarked text and pause: ok")
root.destroy()
