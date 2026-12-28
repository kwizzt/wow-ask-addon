"""Runs the built app on Windows with a stand-in game and a stand-in Claude: python run.py <the app>

Needs uiautomation and pillow. The steps go in this order, since each goes on where the one before it stopped.
"""
import ctypes
import os
import subprocess
import sys
import time

import copying
import corners
import popup
import settings
from screen import GAME, POPUP, SETTINGS, click, close, copy, front, shown, u, wait, window
from stand_ins import GAME_CODE, work


def start(program):
    """The app, hidden, and the game."""
    u.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 0)  # this machine has animations off, people have them on
    env = dict(os.environ, PATH=work + os.pathsep + os.environ["PATH"], LOCALAPPDATA=work)
    copy("nothing yet")
    app = subprocess.Popen([program, "--hidden"], env=env)
    wait("the app starts", lambda: window(POPUP), 40)
    time.sleep(4)
    assert not shown(), "the popup was showing at the start"
    assert not window(SETTINGS), "the settings opened by themselves"
    again = subprocess.Popen([program], env=env)
    assert again.wait(20) == 0 and app.poll() is None, "a second copy should close itself"
    wait("starting it again opens the settings", lambda: window(SETTINGS))
    time.sleep(3)
    close(SETTINGS)
    wait("the settings close", lambda: not window(SETTINGS))
    assert app.poll() is None, "closing the settings ended the app"
    game = subprocess.Popen([sys.executable, "-c", GAME_CODE])
    wait("the game opens", lambda: window(GAME))
    time.sleep(1)
    click(300, 600)
    wait("the game is in front", lambda: front(GAME))
    print("ok    starts hidden, and only once")
    return app, game


def measure(program):
    """What it uses while nothing happens."""
    names = "Get-Process | Where-Object { $_.ProcessName -eq 'Sagestone' }"
    out = subprocess.run(["powershell", "-NoProfile", "-Command", "$a = %s; $c = ($a | Measure-Object CPU -Sum).Sum; "
                          "Start-Sleep 10; $a = %s; 'memory {0:n0} MB ({2:n0} in use while hidden), idle CPU {1:n2}%% of one core' -f "
                          "(($a | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB), "
                          "((($a | Measure-Object CPU -Sum).Sum - $c) * 10), (($a | Measure-Object WorkingSet64 -Sum).Sum / 1MB)" % (names, names)], capture_output=True, text=True)
    print("info ", out.stdout.strip() or out.stderr[-300:])
    print("info  size of the program: %.1f MB" % (os.path.getsize(program) / 1e6))


app, game = start(sys.argv[1])
copying.a_question()
copying.a_follow_up()
copying.the_shortcut()
copying.more_questions()
popup.everything_is_found()
popup.thinking(app)
popup.a_long_answer(app)
popup.copy_and_paste()
popup.another_model()
popup.dragged()
popup.saved_answers_and_past_chats()
settings.opened_from_the_icon()
settings.start_with_windows()
settings.paused()
settings.place_model_and_effort()
settings.another_shortcut()
settings.themes()
settings.try_claude()
settings.made_small()
settings.versions_and_updates()
settings.closed(app)
corners.the_taskbar_restarts()
corners.closed_while_choosing_keys()
corners.answers_while_the_menu_is_open(app)
measure(sys.argv[1])
app.kill(), game.kill()
