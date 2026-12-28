"""A question copied in the game: it is asked once, its answer shows over the game, and the game keeps the keyboard."""
import os
import time

from screen import ENTER, ESC, GAME, POPUP, SHORTCUT, box, click, copy, drawn, front, press, shown, wait
from stand_ins import SAVED, asked, block, models, work

ITEM = "Options: model=opus effort=high\nQuestion: [Flame Wrath] Is this an upgrade for any of my equipment sets? \u00e9\n\n" \
       "Linked item (ID 1):\nFlame Wrath\nRequires Level 51\n\nCharacter: level 54 Human Paladin\nZone: Blackrock Depths"


def a_question():
    """Something else that is copied is left alone."""
    copy("my bank account")
    time.sleep(1.5)
    assert not shown() and not asked(), "unmarked text was used"
    click(300, 600)
    began = time.time()
    copy(block(1, ITEM))
    wait("the popup is drawn", drawn)
    print("ok    popup drawn %.1f s after copying (PowerShell included)" % (time.time() - began))
    wait("Claude is asked", asked)
    assert asked()[0] == ITEM.split("\n", 1)[1], repr(asked()[0][:200])
    assert front(GAME), "the popup took the keyboard from the game"
    press(ord("W"))
    time.sleep(0.5)
    assert open(os.path.join(work, "game-keys.txt")).read().lower() == "w", "typing did not reach the game"
    time.sleep(2.5)
    print("ok    asks once, the game keeps the keyboard; popup is", box().right - box().left, "x", box().bottom - box().top)


def a_follow_up():
    """Typed in the popup, after clicking in it."""
    tall = box().bottom - box().top
    click(box().left + 126, box().bottom - 34)
    wait("clicking lets you type", lambda: front(POPUP))
    time.sleep(0.4)
    press(ord("H")), press(ord("I")), press(ENTER)
    wait("the typed question is asked", lambda: len(asked()) == 2)
    assert "New message:\nQuestion: hi" in asked()[1] and "You answered: VERDICT" in asked()[1], repr(asked()[1][-300:])
    time.sleep(1.5)
    assert box().bottom - box().top > tall, "the popup did not grow"
    press(ESC)
    wait("Esc hides it", lambda: not shown(), 3)
    wait("and goes back to the game", lambda: front(GAME), 3)
    print("ok    follow-up, growing, Esc")


def the_shortcut():
    """Shows the popup, ready to type, and hides it."""
    press(*SHORTCUT)
    wait("the shortcut shows it", drawn, 5)
    wait("ready to type", lambda: front(POPUP), 3)
    time.sleep(0.4)
    press(ord("Y")), press(ENTER)
    wait("a question typed after the shortcut", lambda: len(asked()) == 3)
    time.sleep(2)
    press(*SHORTCUT)
    wait("the shortcut hides it", lambda: not shown(), 3)
    wait("back to the game again", lambda: front(GAME), 3)
    print("ok    shortcut")


def more_questions():
    """With the model that was picked in the app since, also while an answer is on its way."""
    os.makedirs(os.path.dirname(SAVED), exist_ok=True)
    with open(SAVED, "w") as f:
        f.write('{"model": "haiku"}')
    copy(block(2, "Options: model=opus effort=high\nQuestion: Where should I level?\n\nCharacter: level 54 Human Paladin"))
    click(300, 600)
    wait("a question copied later", lambda: len(asked()) == 4)
    copy(block(3, "Question: Is it far?\n\nCharacter: level 54 Human Paladin"))
    click(300, 600)
    wait("one copied while Claude is busy", lambda: len(asked()) == 5)
    assert models() == ["sonnet", "sonnet", "sonnet", "haiku", "haiku"], models()
    print("ok    the app's model is used, not an older addon's")
    wait("it hides by itself", lambda: not shown(), 30)
    print("ok    hides by itself")
