"""Sets up Ask Claude for the current Windows user. No administrator rights needed.

Copies the addon into WoW Forever's AddOns folder, copies the app into your own
AppData folder, and adds Desktop and Start menu shortcuts. Safe to run again to update.

  --window   show problems in a message box (used by AskClaudeSetup.exe)
  --remove   take the addon and shortcuts away again (used when uninstalling)
"""
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
FLAVOR = "_forever_"


def app_folder():
    return os.path.join(os.environ["LOCALAPPDATA"], "AskClaude")


def remembered():
    """The WoW Forever folder used last time."""
    try:
        with open(os.path.join(app_folder(), "wow-folder.txt"), encoding="utf-8") as f:
            return f.read().strip()
    except OSError:
        return ""


def candidates():
    """Folders that may be the main World of Warcraft folder."""
    if remembered():
        yield remembered()
    try:
        import winreg
        for key in (r"SOFTWARE\WOW6432Node\Blizzard Entertainment\World of Warcraft",
                    r"SOFTWARE\Blizzard Entertainment\World of Warcraft"):
            try:
                with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key) as k:
                    path = winreg.QueryValueEx(k, "InstallPath")[0]
                yield path
                yield os.path.dirname(path.rstrip("\\/"))
            except OSError:
                pass
    except ImportError:
        pass
    for drive in "CDEFGH":
        for sub in (r"Program Files (x86)", r"Program Files", "Games", ""):
            yield os.path.join(drive + ":\\", sub, "World of Warcraft")


def forever_folder(path):
    """Accept the WoW folder, the _forever_ folder, or anything inside it."""
    path = os.path.abspath(path)
    while True:
        if os.path.basename(path).lower() == FLAVOR and os.path.isdir(path):
            return path
        inner = os.path.join(path, FLAVOR)
        if os.path.isdir(inner):
            return inner
        parent = os.path.dirname(path)
        if parent == path:
            return None
        path = parent


def find_wow():
    for path in candidates():
        if os.path.isdir(path):
            found = forever_folder(path)
            if found:
                return found
    print("I couldn't find WoW Forever. Pick your World of Warcraft folder in the window that opens.")
    from tkinter import Tk, filedialog
    root = Tk()
    root.withdraw()
    root.attributes("-topmost", True)
    chosen = filedialog.askdirectory(title="Pick your World of Warcraft folder", parent=root)
    root.destroy()
    return forever_folder(chosen) if chosen else None


def install_addon(forever):
    target = os.path.join(forever, "Interface", "AddOns", "AskClaude")
    shutil.copytree(os.path.join(HERE, "addon", "AskClaude"), target, dirs_exist_ok=True)
    return target


def install_app(target):
    skip = shutil.ignore_patterns("__pycache__")
    shutil.copytree(os.path.join(HERE, "app"), target, dirs_exist_ok=True, ignore=skip)
    # AskClaudeSetup.exe keeps its own copy for uninstalling: keep that one current too.
    kept = os.path.join(target, "setup")
    if os.path.isdir(kept) and os.path.abspath(kept) != HERE:
        shutil.copy(os.path.join(HERE, "install.py"), kept)
    return os.path.join(target, "ask_claude.py")


def remove():
    """Delete only the files this setup added."""
    forever = remembered()
    if forever:
        addon = os.path.join(forever, "Interface", "AddOns", "AskClaude")
        for name in ("AskClaude.lua", "AskClaude.toc", "Bindings.xml"):
            try:
                os.remove(os.path.join(addon, name))
            except OSError:
                pass
        try:
            os.rmdir(addon)  # only succeeds if nothing else is in it
        except OSError:
            pass
    shutil.rmtree(os.path.join(app_folder(), "lib"), ignore_errors=True)
    try:
        os.remove(os.path.join(app_folder(), "icon.ico"))
    except OSError:
        pass
    subprocess.run(["powershell", "-NoProfile", "-Command", "foreach ($place in 'Desktop', 'Programs') {"
                    " Remove-Item (Join-Path ([Environment]::GetFolderPath($place)) 'Ask Claude.lnk')"
                    " -ErrorAction SilentlyContinue }"], creationflags=subprocess.CREATE_NO_WINDOW)


SHORTCUTS = """
$shell = New-Object -ComObject WScript.Shell
foreach ($place in 'Desktop', 'Programs') {
  $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath($place)) 'Ask Claude.lnk'))
  $link.TargetPath = $env:ASK_PYTHON
  $link.Arguments = '"' + $env:ASK_SCRIPT + '"'
  $link.WorkingDirectory = Split-Path $env:ASK_SCRIPT
  $link.IconLocation = Join-Path (Split-Path $env:ASK_SCRIPT) 'icon.ico'
  $link.Save()
}
"""


def make_shortcuts(script):
    windowed = os.path.join(os.path.dirname(sys.executable), "pythonw.exe")
    env = dict(os.environ, ASK_SCRIPT=script,
               ASK_PYTHON=windowed if os.path.exists(windowed) else sys.executable)
    subprocess.run(["powershell", "-NoProfile", "-Command", "$ErrorActionPreference='Stop';" + SHORTCUTS],
                   env=env, check=True, creationflags=subprocess.CREATE_NO_WINDOW)


def main():
    if sys.platform != "win32":
        sys.exit("This setup is for Windows.")
    if "--remove" in sys.argv:
        remove()
        return
    if not os.path.isdir(os.path.join(HERE, "addon")):
        sys.exit("Unzip the whole AskClaude folder first, then run this again.")
    problems = []

    forever = find_wow()
    if forever:
        try:
            print("Addon installed: " + install_addon(forever))
        except OSError as e:
            problems.append("The addon wasn't copied: %s" % e)
    else:
        problems.append("The addon wasn't copied: no %s folder found there." % FLAVOR)

    script = install_app(app_folder())
    if forever:
        with open(os.path.join(app_folder(), "wow-folder.txt"), "w", encoding="utf-8") as f:
            f.write(forever)
    print("App installed:   " + script)
    try:
        make_shortcuts(script)
        print("Shortcuts added: Desktop and Start menu, named Ask Claude")
    except (OSError, subprocess.CalledProcessError) as e:
        problems.append("The shortcuts weren't made: %s\nStart the app with:  py -3 \"%s\"" % (e, script))

    print("\n" + ("\n".join(problems) if problems else
                  "All done. Restart WoW, then open Ask Claude from your desktop and press Test Claude."))
    if problems and "--window" in sys.argv:
        from tkinter import Tk, messagebox
        root = Tk()
        root.withdraw()
        messagebox.showwarning("Ask Claude setup", "\n\n".join(problems), parent=root)
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
