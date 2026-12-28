# Changes

## 0.18.1

- Restart WoW after this update. The addon is now made of several files, and `/reload` doesn't find new ones.
- The code of the addon and the app was cleaned up. Everything works as before.
- Fixed: after pressing your key on something in chat during combat, your next typed question could be treated as if it was about that.

## 0.18.0

- Past chats: the clock at the top of the popup lists your last 100 chats. Open one to read it or go on with it, or delete it. They're kept on your computer only.
- The same question within 12 hours gets its saved answer right away, without using your plan. It says so below the answer, with a button to ask again. A change in your gear, equipment sets, level or quest progress counts as a new question.
- Pick a version: under **Updates** in the settings you're on the latest by default. **Choose** lists the versions in your channel, and you can install any of them, older ones too. Stable lists finished versions, Beta lists all of them.
- A link to Sagestone's GitHub page is at the top of the settings.
- New chat is now a plus at the top of the popup.

## 0.17.2

- The popup's window is now exactly as large as what you see. The invisible edge around it, which got in the way of clicks on the game, is gone, and so is the soft shadow that needed it.
- Quest chains show the level of each quest. With Questie installed, the addon sends the chain and its levels along when you ask about a linked quest.

## 0.17.1

- Fixed: the crafting list showed an empty square instead of the icon of what you're making.

## 0.17.0

- The program, its folders and the addon are now all named Sagestone. Your settings and your key move along. Restart WoW after this update. If you pinned the app to the taskbar, unpin it and pin it again.
- The command is now `/ss`, and replaces `/sagestone` and `/claude`. Change it in your macros too: `/ss hover`, `/ss clean`.
- Clean up bags: a Sagestone button in your bag window sorts everything in your bags into keep, sell, auction and safe to destroy, with the reason, and marks the items in the same colors. It only shows the list and never sells or destroys anything. One more button asks about the items it isn't sure of, and the popup labels each one keep, sell, auction or destroy. Also `/ss clean`.
- Open each of your profession windows once, so it knows which materials your recipes use. Do the same on your alts, and it keeps what they need too.
- Bagnon works as well as Baganator: bags and banks of all your characters, and the cleanup button in its window. Pick where bags and banks come from under Options, or by right-clicking the button. Without either, Sagestone reads this character's bags from the game.
- Auction prices from Auctionator or TradeSkillMaster, if you have one: the cleanup list shows what things are worth and sends you to a vendor when that pays about as much, the crafting list compares making with buying, and Claude gets the price of an item you ask about. Pick which one under Options, or turn prices off.
- The app's settings show which folder it's in. Press Move to put it in another one.
- Send is dimmed until there's something to send, in the game and in the popup.
- Beta versions: pick Stable or Beta under Updates in the app's settings. Beta offers new versions before they're fully tested.

## 0.16.0

- The installer lets you pick the folder. To move Sagestone, run the installer again and pick another one: your settings, your key and the addon stay as they are, and updates stay in that folder.
- The installer can set Sagestone to start with Windows. The same switch in the settings is now near the top.

## 0.15.0

- Hover over a recipe in your profession window, press your key and type how many you're making. The box shows for each material how many you need, how many you can use from your bags and bank, and how many to buy.
- The list follows your bags while it's open. At the auction house, Shift+click a material to put it in the search box.
- It also works on recipes people link in chat. Nothing is sent to Claude for this, so there's no Ctrl+C.

## 0.14.0

- Quest chains show as a numbered list: each quest's name, where to go and what to do, with the one you're on marked and tags for group, dungeon and raid quests.
- A long quest chain starts at its first quest instead of scrolling to its end.

## 0.13.0

- The app and the addon are now called Sagestone, with a new icon. Your settings, your key and your popup's place are kept.
- Themes for the popup and the settings: Gilded, Parchment, Arcane and Forge. Midnight is the look you had, and stays until you pick another one in the settings.
- In the game, your key is now under Options > Keybindings > Sagestone, and /sagestone works like /claude.

## 0.12.0

- The popup and the settings are now painted by the app itself instead of a web engine. They look and work the same, but need about 6 MB of memory instead of 100, and the program is a sixth of the size.
- Fixed: once in a while, copying something in another program could fail while the app was open.
- Fixed: raw text could flash by when an answer arrived all at once.
- Fixed: closing the settings while choosing a new shortcut left you without one.

## 0.11.0

- Pick the model and thinking effort at the top of the popup.
- Ask again: after switching, get a new answer to the same question.
- The game's menu no longer has its own model and effort. The popup and the settings share one choice.

## 0.10.0

- Your key now works on links people post in chat, on quests in your quest log and tracker (Questie's too), and in a quest giver's window.
- Hovering over a chat link shows its tooltip, with a reminder of your key. Turn either off in the menu next to Send.
- For a quest, the box shows right away what's left to do, or whether you can pick it up. Needs Questie for quests that aren't in your log.
- Quest answers come in parts: what to do next, where, what you already have, and which reward suits your sets.

## 0.9.1

- Fixed: verdicts sometimes showed as plain text instead of colored rows.

## 0.9.0

- A new app, rebuilt from scratch. The popup grows and fades smoothly, answers appear as Claude writes them, and it uses almost no processor time while you play.
- The app now lives by the clock. Click its icon for settings, setup and updates. Chatting happens in the popup.
- It puts the addon into WoW and keeps it up to date by itself.
- A question you copy while Claude is busy is answered next, instead of being dropped.
- The popup remembers where you put it, and the app can start with Windows.
- Gone: the light theme, and the Watch the game test.

## 0.8.1

- Fixed: the copied text no longer covers "Press Ctrl+C to ask" in the game.
- You can pick which equipment sets to compare gear with, in the in-game box's menu. Sets with fewer than 8 items start unticked.
- Sets that use the same item get one verdict together.
- The popup fades and slides in and out instead of blinking, and has rounded corners on Windows 11.

## 0.8.0

- Answers open in a small window over the game, where you can keep chatting. You no longer paste them back with Ctrl+V.
- Ctrl+Shift+Space shows or hides that window. You can change the keys in Settings.
- A small box replaces the big in-game window. One key does both jobs: over an item it asks about it, and anywhere else you can type a question.
- Questions you type in the app include your character's details from your last question in the game.
- "Send bags and banks" now covers your alts, listed by name. Asking about an item sends only where you have it, and the full lists go only with questions you type.
- Test, off by default: send questions without copying. Turn on Watch the game in the app's Settings, and "Send without copying" in the in-game box's menu. The app then reads a code the addon shows in the corner of the game.

## 0.7.0

- A new look, with dark and light themes.
- Gear answers show a verdict for each of your sets.
- You can type follow-up questions in the app.
- You can pick the model and thinking effort in the game. Until you do, the app's settings apply.

## 0.6.0

- There is now a normal Windows installer. Python is included.
- The app can install Claude Code and sign you in from buttons.

## 0.5.0

- The app now checks for updates and installs them when you press Install.
