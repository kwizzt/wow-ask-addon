"""A stand-in Claude and a stand-in game, in a folder of their own that the app also keeps its settings in."""
import json
import os
import sys
import tempfile

work = tempfile.mkdtemp()
SAVED = os.path.join(work, "Sagestone", "settings.json")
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

GAME_CODE = '''import tkinter
r = tkinter.Tk(); r.title("World of Warcraft"); r.geometry("1000x700+10+10"); r.configure(bg="#406040")
r.bind("<Key>", lambda e: open(%r, "a").write(e.char)); r.mainloop()''' % os.path.join(work, "game-keys.txt")


def asked():
    try:
        with open(log, encoding="utf-8") as f:
            return f.read().split("\n=====\n")[:-1]
    except OSError:
        return []


def models():
    with open(os.path.join(work, "models.txt")) as f:
        return f.read().split()


def saved():
    with open(SAVED) as f:
        return json.load(f)


def checksum(data):
    h = 7
    for b in data:
        h = (h * 31 + b) % 65521
    return "%04x" % h


def block(qid, body):
    data = body.encode("utf-8")
    return "[[WOWASK:v1:%d:%d:%s]]\r\n%s\r\n[[/WOWASK]]" % (qid, len(data), checksum(data), body.replace("\n", "\r\n"))
