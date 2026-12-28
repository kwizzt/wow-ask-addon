# <img src="app/icons/icon.png" width="40" align="top" alt=""> Sagestone

An unofficial World of Warcraft: Forever addon for asking Claude about items, quests and gear, with a Windows app that shows the answers over the game. Not made or endorsed by Anthropic or Blizzard.

- Compares an item with each of your saved equipment sets
- Checks whether a leftover quest item is still needed (uses Questie's data)
- Works out what to buy for crafting
- Sorts your bags into keep, sell, auction and safe to destroy
- Uses auction prices from Auctionator or TradeSkillMaster, if you have one
- Can include bags and banks, your alts' too (uses Baganator's or Bagnon's data)
- Comes in five themes: Midnight, Gilded, Parchment, Arcane and Forge

## Set up (Windows)

1. Close World of Warcraft, then download and run [SagestoneSetup.exe](https://github.com/kwizzt/wow-ask-addon/releases/latest/download/SagestoneSetup.exe). You can pick the folder, and whether it starts with Windows. To move it later, press **Move** in the app's settings, or run the installer again.
2. **Sagestone** opens. It puts the addon into WoW by itself. If it asks, press **Install** to get Claude Code, then **Sign in**. You need a Claude plan that includes Claude Code.
3. Start WoW in windowed or windowed fullscreen, and set your key under **Options > Keybindings > Sagestone**.

After that the app waits by the clock. Click its icon for settings, themes and updates. To remove everything, uninstall **Sagestone (unofficial)** in Windows settings.

The app isn't signed, so Windows may warn about an unknown publisher (**More info > Run anyway**). If Smart App Control is on, it blocks the app completely.

**Optional addons:** Questie for leftover quest item checks, and Baganator or Bagnon for your banks and your alts' bags. Auctionator or TradeSkillMaster for auction prices. If you have more than one, pick under **Options** in the question box.

**Addon only:** download `SagestoneAddon.zip` from [Releases](../../releases/latest), copy the `Sagestone` folder in it into `World of Warcraft\_forever_\Interface\AddOns\`, and paste the copied questions into any Claude chat.

## Use it

- **An item:** hover over it, press your key, then Ctrl+C. The answer opens in a small window over the game, and you can keep chatting there. Play in windowed fullscreen so it stays visible. Gear is compared with your saved equipment sets, and you pick which ones in the menu next to **Send**.
- **A quest:** the same key works on quests in your log and tracker. With Questie, the check of leftover quest items is ready about 15 to 30 seconds after you log in.
- **A recipe:** hover over it in your profession window, press the key and type how many you're making. You see what to use from your bags and bank, and what to buy. No Ctrl+C needed. At the auction house, Shift+click a material to search for it.
- **Clean up bags:** press the Sagestone button in your bag window, or type `/ss clean`. It shows what to keep, sell, auction or destroy, and never does any of it for you. Open each profession window once first, so it knows which materials you use.
- **Links in chat:** hover over an item or quest someone posted and press the key. No need to click it.
- **Any question:** press the same key while not over any of those, type it, press Enter, then Ctrl+C. Shift+click or Ctrl+click an item to link it.
- **In a macro:** `/ss hover` does what your key does.
- **Bring the answers back:** Ctrl+Shift+Space, which you can change in the app's Settings.
- **Past chats:** press the clock at the top of the popup to read or go on with your last 100 chats.

## Beta versions

In the app's settings, set **Updates** to **Beta** to get new versions before they're fully tested. Switch back to **Stable** any time: you keep the beta you have until a newer finished version is out.

To go to one particular version, press **Choose** under **Updates**. The list starts at 0.17.0-beta.4, because older ones had another name and would leave two copies.

## Good to know

- While the app is open and not paused, it checks everything you copy for the addon's marker. Unmarked text is dropped: not saved, logged or sent.
- Questions from the addon and their answers are saved on your computer in `%LOCALAPPDATA%\Sagestone\past.json`, for past chats and saved answers. **Delete all** in the list of past chats clears it.
- What you copy goes to Claude with your level, race, class, zone, professions, gear and equipment sets. For an item that isn't gear, the quests that use it go along, or without Questie's data the ID numbers of the quests you've completed. Character names only go along when **Send bags and banks** is ticked.
- Windows clipboard history (Win+V), if it's on, keeps your questions.
- The app asks GitHub every few hours if there is a newer version, and only installs one when you press **Install**.
- Blizzard has not approved the companion app. Use it at your own risk.

## Release it

Run **Actions > Release > Run workflow** and pick who gets it. **beta** publishes the version in the code as its next beta, such as 0.17.0-beta.2, for people who picked Beta. **stable** publishes it for everyone.

## Build it

`app` is the Windows app (Rust, which paints its own windows), `addon` is the WoW addon, and `installer` builds and tests the setup. The checks of the addon run anywhere with `lua5.1 app/test/bags.lua`. The checks of the finished app are in `app/test/windows`, and `installer/test.ps1` runs them on a clean Windows machine. Run `installer/build.ps1` on Windows with Rust and Inno Setup.

The themes use changed copies of free fonts: see [FONTS.txt](app/fonts/FONTS.txt).
