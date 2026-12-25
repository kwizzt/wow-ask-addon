ASK CLAUDE - setup for Windows

1. Claude Code (lets the app use your Claude plan)
   Open PowerShell and run:   irm https://claude.ai/install.ps1 | iex
   Then run it once and sign in with your Claude account:
   & "$HOME\.local\bin\claude.exe"

2. Python 3
   winget install -e --id Python.Python.3.13

3. Ask Claude
   In PowerShell, type  py -3  and a space, drag install.py from this folder
   into the window, and press Enter. Run it again to update.
   Restart WoW, then set your keys under Options > Keybindings > Ask Claude.

4. Open Ask Claude from your desktop and press "Test Claude".
   Tick Pause, or close the app, before copying anything private.

ADDON ONLY: skip 1, 2 and 4. Copy addon\AskClaude into
World of Warcraft\_forever_\Interface\AddOns\ and paste the copied block into
any Claude chat yourself.

TO REMOVE: delete the AskClaude folders in AddOns and in %LOCALAPPDATA%, and
the two Ask Claude shortcuts.

USING IT
   Item:      hover, press your key, Ctrl+C, wait for the chime,
              click the text box, Ctrl+V.
   Gear:      same key. It compares the item with each set saved in the
              game's Equipment Manager, such as Ret and Prot.
   Quest item: same key. A "Quick check" line says whether a quest still needs
              it, using Questie's data. No copying needed for that part.
              Ready about 15-30 seconds after you log in.
   Question:  type /claude, write it, Shift+click or Ctrl+click items to link
              them, press Send, Ctrl+C, wait, Ctrl+V.
   Bank:      tick "Send bags and bank" to include what this character has
              stored. Needs Baganator/Syndicator. Off until you tick it.
   Macro:     /claude hover    (use it from a key while hovering)

GOOD TO KNOW
   - Ctrl+C sends the question to Claude, along with your level, race, class,
     zone, professions, gear and equipment sets. Your character's name isn't included.
   - For non-gear items it also sends the quests that use the item. If Questie
     has none, it sends the ID numbers of the quests you've completed.
   - The app asks GitHub every few hours if there is a newer version. It only
     installs one when you press Install. Type /reload in WoW afterwards.
   - Text without the addon's marker is dropped: not saved, logged or sent.
   - Windows clipboard history (Win+V), if on, keeps questions and answers.
   - Blizzard has not approved this app. Use it at your own risk.
