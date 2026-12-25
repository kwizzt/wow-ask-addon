ASK CLAUDE - setup for Windows

The easy way is AskClaudeSetup.exe from
https://github.com/kwizzt/wow-ask-addon/releases/latest

To set up from this folder instead, you need Python 3:
1. In PowerShell, type  py -3  and a space, drag install.py from this folder
   into the window, and press Enter.
2. Open Ask Claude from your desktop. Press Install and Sign in if it asks.
3. Restart WoW, then set your keys under Options > Keybindings > Ask Claude.

Tick Pause, or close the app, before copying anything private.

ADDON ONLY: copy addon\AskClaude into
World of Warcraft\_forever_\Interface\AddOns\ and paste the copied block into
any Claude chat yourself.

TO REMOVE: delete the AskClaude folders in AddOns and in %LOCALAPPDATA%, and
the two Ask Claude shortcuts.

USING IT
   Item:      hover, press your key, then Ctrl+C. The answer opens in a small
              window over the game. Click in it to ask more.
              Play in windowed fullscreen, or it may stay behind the game.
   Gear:      same key. It compares the item with each set saved in the
              game's Equipment Manager, such as Ret and Prot. Pick which ones in
              the menu next to Send.
   Quest item: same key. The box says right away whether a quest still needs
              it, using Questie's data. No copying needed for that part.
              Ready about 15-30 seconds after you log in.
   Question:  same key while not over an item, or type /claude. Write it,
              Shift+click or Ctrl+click items to link them, Enter, Ctrl+C.
   Popup:     Ctrl+Shift+Space shows or hides the answers. Questions typed
              there use your character's details from your last question in
              the game. Change the keys in the app's Settings.
   Bank:      tick "Send bags and banks" to include what you and your alts have
              stored. Needs Baganator/Syndicator, and each alt logged in once
              with it. Questions you type get the full lists. Asking about an
              item only sends where you have that item. Off until you tick it.
   Macro:     /claude hover    (use it from a key while hovering)

GOOD TO KNOW
   - Ctrl+C sends the question to Claude, along with your level, race, class,
     zone, professions, gear and equipment sets. Character names go along
     only when "Send bags and banks" is ticked.
   - For non-gear items it also sends the quests that use the item. If Questie
     has none, it sends the ID numbers of the quests you've completed.
   - The app asks GitHub every few hours if there is a newer version. It only
     installs one when you press Install. Type /reload in WoW afterwards.
   - Text without the addon's marker is dropped: not saved, logged or sent.
   - Windows clipboard history (Win+V), if on, keeps your questions.
   - Blizzard has not approved this app. Use it at your own risk.
