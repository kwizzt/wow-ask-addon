# WoW Ask Addon

An unofficial World of Warcraft: Forever addon for asking Claude about items, quests and gear, with an optional Windows app that brings the answers back into the game. Not made or endorsed by Anthropic or Blizzard.

- Compares an item with each of your saved equipment sets
- Checks whether a leftover quest item is still needed (uses Questie's data)
- Can include your bags and bank (uses Baganator's data)

## Set up (Windows)

Open PowerShell and run:

```powershell
irm https://raw.githubusercontent.com/kwizzt/wow-ask-addon/main/setup.ps1 | iex
```

It installs [Claude Code](https://claude.com/claude-code) and Python if you don't have them, then the addon and app, and opens your browser to sign in. You need a Claude plan that includes Claude Code. You can [read the script](setup.ps1) first.

Then restart WoW and set your keys under **Options > Keybindings > Ask Claude**. Later updates come through the app's **Install** button.

**Optional addons:** Questie for leftover quest item checks, and Baganator for sending your bags and bank.

**Addon only:** download `AskClaude.zip` from [Releases](../../releases/latest), copy `addon\AskClaude` into `World of Warcraft\_forever_\Interface\AddOns\`, and paste the copied questions into any Claude chat.

## Good to know

- While the app is open and not paused, it checks everything you copy for the addon's marker. Unmarked text is dropped: not saved, logged or sent.
- Blizzard has not approved the companion app. Use it at your own risk.
