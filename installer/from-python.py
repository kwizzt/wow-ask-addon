"""Ships as install.py in AskClaude.zip, which versions 0.5 to 0.8 download when you press Install.

It moves them to the new app: runs its installer, then leaves a one-line ask_claude.py in place
of the old app, because that is what the old app opens when it is done. The new app removes the
old files once they are no longer in use.
"""
import os
import subprocess
import sys

here = os.path.dirname(os.path.abspath(__file__))
folder = os.path.join(os.environ["LOCALAPPDATA"], "AskClaude")
app = os.path.join(os.environ["LOCALAPPDATA"], "Sagestone", "Sagestone.exe")
done = subprocess.run([os.path.join(here, "SagestoneSetup.exe"), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
if done.returncode or not os.path.exists(app):
    sys.exit("The new version didn't install (code %s)." % done.returncode)
with open(os.path.join(folder, "ask_claude.py"), "w", encoding="utf-8") as f:
    f.write("import subprocess\nsubprocess.Popen([%r])\n" % app)
print("Installed. Open Sagestone from your desktop.")
