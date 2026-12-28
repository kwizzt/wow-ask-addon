"""The popup, used with the mouse, the keyboard and a screen reader."""
import ctypes
import time

from screen import (CTRL, ENTER, ESC, GAME, POPUP, SHORTCUT, box, clip, click, color, copy, drag, drawn, front, hit, names_in, part, picture, press, shown,
                    type_in, u, wait, wheel)
from stand_ins import asked, block, models, saved


def cpu(app):
    """Seconds the app has used so far."""
    t = [ctypes.c_uint64() for _ in range(4)]
    ctypes.windll.kernel32.GetProcessTimes(ctypes.c_void_p(int(app._handle)), *map(ctypes.byref, t))
    return (t[2].value + t[3].value) / 1e7


def summon():
    press(*SHORTCUT)
    wait("the popup is summoned", drawn, 5)
    wait("ready to type", lambda: front(POPUP), 3)
    time.sleep(0.4)


def everything_is_found():
    """By a screen reader. And the window is no larger than what you see."""
    summon()
    hit(POPUP, "New chat")
    found = names_in(POPUP)
    assert all(w in found for w in ("Sagestone", "Sonnet, medium", "New chat", "Close", "Your question", "Send")), found
    b = box()
    assert color(b.left + 1, b.top + 1)[1] > 80, "the game shows through at the round corners, not %r" % (color(b.left + 1, b.top + 1),)
    assert b.right - b.left == 412, "the popup is %d wide, with something invisible beside it" % (b.right - b.left)
    print("ok    a screen reader finds everything in the popup")


def thinking(app):
    """A question that takes a while."""
    count = len(asked())
    type_in("slow one?")
    assert part(POPUP, "Your question").GetValuePattern().Value == "slow one?", "the field says what is in it"
    press(ENTER)
    wait("the slow question is asked", lambda: len(asked()) == count + 1)
    time.sleep(0.5)
    before, began = cpu(app), time.time()
    time.sleep(4)
    print("info  CPU while thinking %.1f%% of one core" % ((cpu(app) - before) / (time.time() - began) * 100))
    assert "Thinking" in names_in(POPUP)
    picture("thinking")
    wait("it is answered", lambda: "Western Plaguelands." in names_in(POPUP))
    time.sleep(0.5)


def thumb(b):
    """How far down the scrollbar's handle starts, if there is one."""
    ys = [y for y in range(b.top + 47, b.bottom - 67) if max(abs(p - q) for p, q in zip(color(b.left + 407, y), (0x57, 0x52, 0x5F))) < 8]
    return ys[0] if ys else None


def a_long_answer(app):
    """It scrolls, with the wheel and with the scrollbar."""
    heights = set()
    press(CTRL, ord("A"))
    type_in("a long one")
    press(ENTER)
    before, began = cpu(app), time.time()
    while time.time() - began < 6:
        heights.add(box().bottom - box().top)
    print("info  CPU while a long answer flows in %.1f%% of one core, grew in %d steps" % ((cpu(app) - before) / (time.time() - began) * 100, len(heights)))
    wait("the long answer", lambda: "Answering" not in names_in(POPUP), 30)
    time.sleep(1)
    picture("long")
    b = box()
    low = thumb(b)
    assert low, "there is no scrollbar"
    u.SetCursorPos(b.left + 200, b.top + 200)
    time.sleep(0.2)
    wheel(3)
    assert thumb(b) < low - 20, "the wheel does not scroll (%s, %s)" % (low, thumb(b))
    drag(b.left + 407, thumb(b) + 4, b.left + 407, b.bottom - 32)
    assert abs(thumb(b) - low) < 12, "the scrollbar can't be dragged (%s, %s)" % (low, thumb(b))
    print("ok    long answers scroll")


def copy_and_paste():
    """Out of an answer, and into the field."""
    b = box()
    click(b.left + 76, b.top + 184)
    time.sleep(0.2)
    press(CTRL, ord("A")), press(CTRL, ord("C"))
    time.sleep(0.5)
    assert clip().startswith("Western Plaguelands.") and clip().endswith("in a long answer."), repr(clip()[:80])
    x, y = b.left + 17 + 12, b.top + 184
    u.SetCursorPos(x, y)
    time.sleep(0.6)
    for _ in range(2):
        u.mouse_event(2, 0, 0, 0, 0), u.mouse_event(4, 0, 0, 0, 0)
    press(CTRL, ord("C"))
    time.sleep(0.5)
    assert clip() in "This is one of many words in a long answer." and " " not in clip() and clip(), repr(clip())
    copy("pasted\nwords")
    count = len(asked())
    hit(POPUP, "Your question")
    press(CTRL, ord("A")), press(CTRL, ord("V")), type_in("!"), press(ENTER)
    wait("what was pasted is asked", lambda: len(asked()) == count + 1)
    assert "New message:\nQuestion: pasted words!" in asked()[-1], repr(asked()[-1][-200:])
    print("ok    copy and paste")


def another_model():
    """Picked in the popup, for asking the same again."""
    time.sleep(1.5)
    count = len(asked())
    hit(POPUP, "Sonnet, medium")
    picture("menu")
    hit(POPUP, "Opus")
    assert part(POPUP, "Opus", "RadioButtonControl").GetSelectionItemPattern().IsSelected, "Opus is not chosen"
    assert saved()["model"] == "opus"
    hit(POPUP, "Ask again")
    wait("it is asked again", lambda: len(asked()) == count + 1)
    time.sleep(1.5)
    assert models()[-1] == "opus" and "You answered: Western Plaguelands.\n\nNew message:\nQuestion: pasted words!" not in asked()[-1], repr(asked()[-1][-300:])
    assert names_in(POPUP).count("pasted words!") == 1
    print("ok    picking a model and asking again")


def dragged():
    """It stays where it is put."""
    b = box()
    drag(b.left + 46, b.top + 24, b.left - 204, b.top + 79)
    moved = box()
    assert (moved.left - b.left, moved.top - b.top) == (-250, 55), "moved by %d, %d" % (moved.left - b.left, moved.top - b.top)
    hit(POPUP, "Close")
    wait("it closes", lambda: not shown(), 3)
    wait("and goes back to the game", lambda: front(GAME), 3)
    assert saved()["spot"] == [moved.left, moved.top], saved()
    summon()
    assert (box().left, box().top) == (moved.left, moved.top), "it did not come back to its place"
    press(ESC)
    wait("Esc hides it again", lambda: not shown(), 3)
    print("ok    dragged, and stays there")


def saved_answers_and_past_chats():
    """The same question again gets its saved answer, unless the gear changed. Older chats can go on."""
    ring = "Question: [Old Ring] What is this item?\n\nLinked item (ID 7):\nOld Ring\n\nCharacter: level 54 Human Paladin\nZone: %s\nEquipped gear: %s"
    answered = lambda: "It is better." in names_in(POPUP) and not any(w in names_in(POPUP) for w in ("Thinking", "Answering"))
    count = len(asked())
    copy(block(90, ring % ("Westfall", "Old Helm")))
    wait("a new question is asked", lambda: len(asked()) == count + 1)
    wait("and answered", answered)
    assert "Saved answer" not in names_in(POPUP)
    copy(block(91, ring % ("Duskwood", "Old Helm")))
    wait("the same one gets its saved answer", lambda: "Saved answer, " in names_in(POPUP))
    time.sleep(0.6)
    assert len(asked()) == count + 1, "Claude was asked again"
    picture("saved answer")
    copy(block(92, ring % ("Duskwood", "New Helm")))
    wait("new gear needs a new answer", lambda: len(asked()) == count + 2)
    wait("which comes", answered)
    time.sleep(0.6)
    hit(POPUP, "Past chats")
    wait("the past chats are listed", lambda: "Delete all" in names_in(POPUP), 5)
    time.sleep(0.4)
    assert "slow one?, " in names_in(POPUP), names_in(POPUP)
    picture("past chats")
    hit(POPUP, "slow one?*")
    wait("one opens", lambda: "Western Plaguelands." in names_in(POPUP) and "Delete all" not in names_in(POPUP), 5)
    hit(POPUP, "Your question")
    type_in("go on")
    press(ENTER)
    wait("and goes on", lambda: len(asked()) == count + 3)
    assert "Question: slow one?" in asked()[-1] and "Old Ring" not in asked()[-1], repr(asked()[-1])
    wait("with an answer", lambda: names_in(POPUP).endswith("Send") or "Thinking" not in names_in(POPUP))
    time.sleep(1.5)
    press(ESC)
    wait("Esc hides it after that", lambda: not shown(), 3)
    print("ok    saved answers and past chats")
