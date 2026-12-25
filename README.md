# WoW Ask Addon

An unofficial World of Warcraft: Forever addon for asking Claude about items, quests and gear, with a Windows app that shows the answers over the game. Not made or endorsed by Anthropic or Blizzard.

- Compares an item with each of your saved equipment sets
- Checks whether a leftover quest item is still needed (uses Questie's data)
- Can include bags and banks, your alts' too (uses Baganator's data)

## Set up (Windows)

1. Download and run [AskClaudeSetup.exe](https://github.com/kwizzt/wow-ask-addon/releases/latest/download/AskClaudeSetup.exe).
2. Open **Ask Claude**. If it asks, press **Install** to get Claude Code, then **Sign in**. You need a Claude plan that includes Claude Code.
3. Restart WoW and set your keys under **Options > Keybindings > Ask Claude**.

## Use it

- **An item:** hover over it, press your key, then Ctrl+C. The answer opens in a small window over the game, and you can keep chatting there. Play in windowed fullscreen so it stays visible.
- **Any question:** press the same key while not over an item, type it, press Enter, then Ctrl+C.
- **Bring the answers back:** Ctrl+Shift+Space, which you can change in the app's Settings.

Later updates come through the app's **Install** button. To remove everything, uninstall **Ask Claude (unofficial)** in Windows settings.

The installer isn't signed, so Windows may warn about an unknown publisher or block it. You can use PowerShell instead ([read the script](setup.ps1) first):

```powershell
irm https://raw.githubusercontent.com/kwizzt/wow-ask-addon/main/setup.ps1 | iex
```

**Optional addons:** Questie for leftover quest item checks, and Baganator for sending your bags and bank.

**Addon only:** download `AskClaude.zip` from [Releases](../../releases/latest), copy `addon\AskClaude` into `World of Warcraft\_forever_\Interface\AddOns\`, and paste the copied questions into any Claude chat.

## Good to know

- While the app is open and not paused, it checks everything you copy for the addon's marker. Unmarked text is dropped: not saved, logged or sent.
- **Watch the game** (a test, off by default) lets you ask without copying. While WoW is in front, the app looks at a thin strip in the game's top left corner four times a second for the addon's code. Pictures are never saved or sent.
- Blizzard has not approved the companion app. Use it at your own risk.
