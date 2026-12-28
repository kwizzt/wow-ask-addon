-- Runs the real addon in a pretend game: where bags come from, and what the cleanup list says.
-- lua5.1 app/test/bags.lua
local M = {}
local all, now = {}, 0
local function new(kind, name, parent)
	local o = {kind = kind, parent = parent, children = {}, shown = true, text = "", scripts = {}, w = 20, h = 12, level = 1, left = 500, top = 500, events = {}}
	all[#all + 1] = o
	if parent and parent.children then table.insert(parent.children, o) end
	return setmetatable(o, {__index = function(_, k)
		if M[k] then return M[k] end
		-- Methods nobody checks do nothing, but unknown fields stay nil, as in the game.
		if type(k) == "string" and (k:match("^Set%u") or k:match("^Unregister%u") or k:match("^Register%u") or k:match("^Enable%u") or k:match("^Add%u") or k:match("^Clear%u") or k:match("^Highlight%u")) then
			return function() end
		end
	end})
end
function M:Show() local was = self.shown self.shown = true if not was and self.scripts.OnShow then self.scripts.OnShow(self) end end
function M:Hide() local was = self.shown self.shown = false if was and self.scripts.OnHide then self.scripts.OnHide(self) end end
function M:SetShown(v) if v then self:Show() else self:Hide() end end
function M:IsShown() return self.shown end
function M:IsVisible() local o = self while o do if not o.shown then return false end o = o.parent end return true end
function M:SetText(t) self.text = tostring(t) if self.scripts.OnTextChanged then self.scripts.OnTextChanged(self) end end
function M:GetText() return self.text end
function M:GetNumber() return tonumber(self.text) or 0 end
function M:SetScript(k, f) self.scripts[k] = f end
function M:HookScript(k, f) local old = self.scripts[k] self.scripts[k] = function(...) if old then old(...) end f(...) end end
function M:RegisterEvent(e) self.events[e] = true end
function M:GetStringHeight() return self.h end
function M:GetHeight() return self.h end
function M:GetWidth() return self.w end
function M:SetSize(w, h) self.w, self.h = w, h end
function M:SetHeight(h) self.h = h end
function M:GetLeft() return self.left end
function M:GetRight() return self.left + self.w end
function M:GetTop() return self.top end
function M:GetBottom() return self.top - self.h end
function M:GetCenter() return self.left + self.w / 2, self.top - self.h / 2 end
function M:GetEffectiveScale() return 1 end
function M:GetFrameLevel() return self.level end
function M:SetPoint(...) self.point = {...} end
function M:SetParent(p) self.parent = p end
function M:GetParent() return self.parent end
function M:GetChildren() return unpack(self.children) end
function M:IsObjectType(k) return self.kind == k or k == "Button" and self.kind == "ItemButton" end
function M:GetID() return self.id or 0 end
function M:SetEnabled(on) self.enabled = on end
function M:SetAlpha(a) self.alpha = a end
function M:CreateFontString() local t = new("fs") t.parent = self return t end
function M:CreateTexture() return new("tex") end
function M:SetFocus() end
function M:SetupMenu(f) self.menu = f end
function M:StartMoving() end
function M:SetCursorPosition() end
function M:SetTexture(t) self.texture = t end
function M:NumLines() return 0 end
function CreateFrame(kind, name, parent, template)
	assert(kind ~= "CheckButton" or parent)
	local f = new(kind, name, parent)
	if name then _G[name] = f end
	f.template = template
	return f
end

UIParent, GameTooltip, ItemRefTooltip = new("ui"), new("tip"), new("tip")
GameTooltip.shown, ItemRefTooltip.shown = false, false
UIErrorsFrame = {AddMessage = function(_, t) error("the addon complained: " .. t) end}
UISpecialFrames, tinsert, SOUNDKIT, SlashCmdList = {}, table.insert, {}, {}
PlaySound, hooksecurefunc = function() end, function() end
time, GetTime = os.time, os.clock
debugprofilestop = function() return os.clock() * 1000 end
local later = {}
C_Timer = {After = function(delay, f) later[#later + 1] = {now + delay, f} end}
local function run(seconds)
	local stop = now + seconds
	while true do
		table.sort(later, function(a, b) return a[1] < b[1] end)
		if not later[1] or later[1][1] > stop then break end
		local job = table.remove(later, 1)
		now = job[1]
		job[2]()
	end
	now = stop
end
InCombatLockdown = function() return false end
EventRegistry = {RegisterCallback = function() end}
MenuUtil = nil
LOCALIZED_CLASS_NAMES_MALE = {MAGE = "Mage", DRUID = "Druid", PALADIN = "Paladin"}
ITEM_SPELL_KNOWN = "Already known"
NUM_TOTAL_EQUIPPED_BAG_SLOTS = 5
UnitFullName = function() return "Anna", "Bright" end
GetRealmName = function() return "PvE" end
UnitLevel = function() return 60 end
UnitRace = function() return "Human", "Human", 1 end
UnitClass = function() return "Paladin", "PALADIN", 2 end
GetProfessions = function() return 1, nil, nil, 2 end
GetProfessionInfo = function(i)
	if i == 1 then return "Blacksmithing", 1, 300, 300, 1, 1, 164 end
	return "Fishing", 1, 10, 300, 1, 1, 356
end

-- id = {name, quality, class, equip slot, item level, needed level, price, subtype}
local ITEMS = {
	[6948] = {"Hearthstone", 1, 15, "", 1, 0, 0},
	[1] = {"Broken Tooth", 0, 15, "", 1, 0, 5},
	[2] = {"Old Letter", 1, 12, "", 1, 0, 0},
	[3] = {"Strange Key Part", 1, 12, "", 1, 0, 0},
	[4] = {"Thorium Bar", 1, 7, "", 50, 0, 100},
	[5] = {"Purple Lotus", 1, 7, "", 50, 0, 100},
	[6] = {"Mooncloth", 3, 7, "", 50, 0, 100},
	[7] = {"Ret Helm", 4, 4, "INVTYPE_HEAD", 70, 60, 100},
	[8] = {"Weak Green Helm", 2, 4, "INVTYPE_HEAD", 40, 35, 100},
	[9] = {"Weak Bound Helm", 2, 4, "INVTYPE_HEAD", 40, 35, 100},
	[10] = {"Close Helm", 3, 4, "INVTYPE_HEAD", 68, 60, 100},
	[11] = {"Melon Juice", 1, 0, "", 15, 15, 10},
	[12] = {"Major Healing Potion", 1, 0, "", 55, 45, 10},
	[13] = {"Plans: Known Boots", 2, 9, "", 50, 0, 10, "Blacksmithing"},
	[14] = {"Pattern: Robe", 2, 9, "", 50, 0, 10, "Tailoring"},
	[15] = {"Quest Cloth", 1, 7, "", 50, 0, 10},
	[16] = {"Odd Trinket", 2, 4, "INVTYPE_TRINKET", 30, 30, 10},
	[17] = {"Finished Relic", 1, 12, "", 1, 0, 0},
	[18] = {"Unknown Orb", 1, 12, "", 1, 0, 0},
	[19] = {"Clam", 1, 15, "", 1, 0, 1},
}
local function link(id) return "|cffffffff|Hitem:" .. id .. ":0|h[" .. ITEMS[id][1] .. "]|h|r" end
local function idOf(what) return tonumber(what) or tonumber(tostring(what):match("item:(%d+)")) end
local bags = {
	[0] = {{6948}, {1, 5}, {2}, {3}, {4, 20}, {5, 20}, {5, 20}, {6}, {7}, {8}},
	[1] = {{9, bound = true}, {10}, {11, 5}, {12, 5}, {13}, {14}, {15, 4}, {16}, {17}, {18}, {19, loot = true}},
}
C_Container = {
	GetContainerNumSlots = function(bag) return bags[bag] and #bags[bag] or 0 end,
	GetContainerItemInfo = function(bag, slot)
		local it = bags[bag] and bags[bag][slot]
		if not it then return end
		local f = ITEMS[it[1]]
		return {itemID = it[1], stackCount = it[2] or 1, hyperlink = link(it[1]), itemName = f[1], quality = f[2], isBound = it.bound or false,
			hasLoot = it.loot or false, hasNoValue = f[7] == 0, iconFileID = 1}
	end,
	GetContainerItemLink = function(bag, slot) local it = bags[bag] and bags[bag][slot] return it and link(it[1]) end,
	GetContainerItemQuestInfo = function() return {isQuestItem = false, isActive = false} end,
}
local requested = 0
C_Item = {
	GetItemInfo = function(what) local id = idOf(what) local f = ITEMS[id] if f then return f[1], link(id), f[2], f[5], f[6], "", f[8] or "", 20, f[4], 1, f[7], f[3], 0, 0 end end,
	GetItemInfoInstant = function(what) local id = idOf(what) local f = ITEMS[id] if f then return id, "", f[8] or "", f[4], 1, f[3], 0 end end,
	GetItemNameByID = function(id) return ITEMS[id] and ITEMS[id][1] end,
	GetItemIconByID = function() return 1 end, GetItemQualityByID = function() return 1 end,
	GetDetailedItemLevelInfo = function(what) local f = ITEMS[idOf(what)] return f and f[5] end,
	GetItemCount = function(id, bank) return id == 5 and (bank and 47 or 40) or 0 end,
	RequestLoadItemDataByID = function() requested = requested + 1 end,
}
C_TooltipInfo = {GetHyperlink = function(what)
	local id = idOf(what)
	return {lines = {{leftText = ITEMS[id] and ITEMS[id][1] or "?"}, {leftText = id == 13 and "Already known" or "Some text"}}}
end}
C_EquipmentSet = {
	GetEquipmentSetIDs = function() return {1} end, GetEquipmentSetInfo = function() return "Ret", 1 end,
	GetItemIDs = function() return {[1] = 7, [2] = 90, [3] = 91, [5] = 92, [6] = 93, [7] = 94, [8] = 95, [9] = 96} end,
}
C_QuestLog = {
	GetNumQuestLogEntries = function() return 1 end, GetInfo = function() return {questID = 500, title = "The Key"} end,
	GetQuestObjectives = function() return {{text = "Strange Key Part: 1/4", finished = false}} end,
	IsQuestFlaggedCompleted = function(id) return id == 501 end, GetAllCompletedQuestIDs = function() return {501} end,
}
local QUESTS = {
	[501] = {name = "Letter Home", objectives = {nil, nil, {{2}, {17}}}},
	[502] = {name = "Cloth for Them", objectives = {nil, nil, {{15}}}},
	-- A chain: 510 or its twin for others, then 511, 512 and back to 511, which must not go on forever.
	[509] = {name = "The Start", requiredClasses = 1, nextQuestInChain = 511},
	[510] = {name = "The Start", questLevel = 20, nextQuestInChain = 511},
	[511] = {name = "The Middle", questLevel = 24, preQuestSingle = {509, 510}, nextQuestInChain = 512},
	[512] = {name = "The End", questLevel = -1, preQuestGroup = {-511}, nextQuestInChain = 511},
}
LibQuestieDB = {
	Quest = {GetAllIds = function() return {501, 502} end, Get = function(id, key) return QUESTS[id] and QUESTS[id][key] end},
	Item = {Get = function() end}, Npc = {Get = function() end}, Object = {Get = function() end}, Enum = {},
}
local RECIPES = {[900] = {name = "Boots", learned = true, uses = 4}, [901] = {name = "Later", learned = false, uses = 5}}
C_TradeSkillUI = {
	GetFilteredRecipeIDs = function() return {900, 901} end,
	GetBaseProfessionInfo = function() return {professionName = "Blacksmithing"} end,
	GetRecipeInfo = function(id) return RECIPES[id] end,
	GetRecipeSchematic = function(id)
		return {name = RECIPES[id].name, quantityMin = 1, quantityMax = 1, reagentSlotSchematics = {{reagents = {{itemID = RECIPES[id].uses}}, quantityRequired = 2, reagentType = 1}}}
	end,
}

-- Three bag windows.
local function itemButton(parent, bag, slot, extra)
	local b = CreateFrame("ItemButton", nil, parent)
	b.id = slot
	for k, v in pairs(extra or {}) do b[k] = v end
	if not b.bag then b.GetBagID = function() return bag end end
	return b
end
local function plainButton(parent, left, w) local b = CreateFrame("Button", nil, parent) b.left, b.w, b.h, b.top = left, w or 20, 20, 490 return b end

BagItemAutoSortButton = plainButton(CreateFrame("Frame", "ContainerFrameCombinedBags", UIParent), 700)
ContainerFrameCombinedBags:Hide()

local bagWindow = CreateFrame("Frame", nil, UIParent)
bagWindow.left, bagWindow.w = 500, 300
bagWindow.SortButton = plainButton(bagWindow, 740)
local transfer = plainButton(bagWindow, 718)
itemButton(bagWindow, 0, 2, {BGR = {itemID = 1}})
itemButton(bagWindow, 0, 5, {BGR = {itemID = 999}}) -- another character's item
bagWindow:Hide()
local listener
local function loadBaganator()
	Baganator = {API = {Skins = {GetAllFrames = function() return {} end, RegisterListener = function(f) listener = f end}}}
	local mine = {details = {character = "Anna Bright", className = "PALADIN", realmNormalized = "PvE", faction = "Alliance"}, bags = {{{itemID = 5, itemCount = 40}}}, bank = {{{itemID = 5, itemCount = 7}}}}
	local alt = {details = {character = "Cleo", className = "DRUID", realmNormalized = "PvE", faction = "Alliance"}, bags = {{{itemID = 5, itemCount = 3}}}, bank = {}}
	Syndicator = {API = {GetCurrentCharacter = function() return "a" end, GetAllCharacters = function() return {"a", "c"} end,
		GetByCharacterFullName = function(k) return k == "a" and mine or alt end}}
end
local bagnonWindow = CreateFrame("Frame", nil, UIParent)
bagnonWindow.left = 100
bagnonWindow:Hide()
local function loadBagnon()
	BrotherBags = {
		account = {[13] = {items = {"5;99"}}},
		PvE = {
			["Anna Bright"] = {class = "PALADIN", faction = true, [0] = {items = {"6948", [3] = "5:0:0:0:0:0:0:0:60;40"}}, [6] = {items = {"5;7"}}, equip = {"7"}, mail = {"5;50"}},
			["Bert Stone"] = {class = "MAGE", faction = true, [1] = {items = {[4] = "5;11"}}, [7] = {items = {"77;2"}}},
			["Guild*"] = {faction = true, {items = {"5;500"}}},
		},
		PvP = {["Dora Far"] = {class = "MAGE", faction = true, [0] = {items = {"5"}}}},
	}
	Bagnon = {player = {cache = BrotherBags.PvE["Anna Bright"]}, Inventory = {MenuButtons = {}}}
	itemButton(bagnonWindow, nil, 6, {bag = 0, info = {itemID = 5}, IsCached = function() return false end})
end

local failures = 0
local function check(name, ok, got) print((ok and "ok    " or "FAILED ") .. name .. (ok and "" or ": " .. tostring(got))) if not ok then failures = failures + 1 end end

local which = arg[1]
if not which then
	for _, w in ipairs({"baganator", "bagnon", "both", "none", "prices"}) do
		print("-- " .. w)
		if os.execute("lua5.1 " .. arg[0] .. " " .. w) ~= 0 then failures = failures + 1 end
	end
	os.exit(failures == 0 and 0 or 1)
end

local AH = {[4] = 500, [5] = 30000, [8] = 105, [11] = 9000, [20] = 200000, [19] = 1}
local function loadPrices()
	Auctionator = {API = {v1 = {
		GetAuctionPriceByItemID = function(who, id) assert(type(who) == "string" and type(id) == "number") return AH[id] end,
		GetAuctionPriceByItemLink = function(who, l) assert(type(who) == "string" and l:find("|Hitem:")) return AH[idOf(l)] end,
		GetAuctionAgeByItemID = function(_, id) return id == 5 and 3 or 0 end,
	}}}
	TSM_API = {ToItemString = function(l) return "i:" .. idOf(l) end, GetCustomPriceValue = function(wanted, item)
		assert(wanted:find("DBMarket") and item:find("^i:%d+$"))
		return item == "i:6" and 990000 or item == "i:5" and 40000 or nil
	end}
end
if which == "prices" then loadPrices() end
if which == "baganator" or which == "both" then loadBaganator() end
if which == "bagnon" or which == "both" then loadBagnon() end
dofile((arg[0]:gsub("app/test/bags%.lua$", "")) .. "addon/Sagestone/Sagestone.lua")
for _, f in ipairs(all) do if f.events.ADDON_LOADED then f.scripts.OnEvent(f, "ADDON_LOADED", "Sagestone") end end
local first = {}
for _, l in ipairs(later) do if l[1] == now + 3 then first[1] = l end end
local function fire(event) for _, f in ipairs(all) do if f.events[event] then f.scripts.OnEvent(f, event) end end end

-- What a question would carry: the storage text is what Claude gets.
local copied
local function storageText()
	SagestoneDB.storage = true
	Sagestone_Open()
	for _, f in ipairs(all) do if f.kind == "EditBox" and f.scripts.OnEnterPressed and f:IsVisible() then f.text = "Where is my lotus?" IsShiftKeyDown = function() end f.scripts.OnEnterPressed(f) break end end
	for _, f in ipairs(all) do if f.kind == "EditBox" and f.text:find("^%[%[WOWASK") then copied = f.text end end
	for _, f in ipairs(all) do if f == SagestoneFrame then f:Hide() end end
	return copied or ""
end
local function has(text, part) return text:find(part, 1, true) ~= nil end

-- Picks an entry in the Options menu, and says which ones could be picked.
local function choose(name)
	local offered, picked = {}, false
	local root = {}
	for _, kind in ipairs({"CreateTitle", "CreateDivider", "CreateCheckbox"}) do root[kind] = function() end end
	root.CreateRadio = function(_, text, isOn, pick)
		if name and text:find(name, 1, true) == 1 then pick() picked = isOn() end
		return {SetEnabled = function(_, on) offered[text] = on end}
	end
	for _, f in ipairs(all) do if f.menu then f.menu(f, root) end end
	return picked, offered
end

local text = storageText()
if which == "baganator" or which == "both" then
	check("Baganator's data is used first", has(text, "Bags of Anna Bright (this character): Purple Lotus x40") and has(text, "Bags of Cleo (Druid alt): Purple Lotus x3"), text)
end
if which == "both" then
	check("Bagnon can be picked in the menu", choose("Bagnon"), "")
	text = storageText()
	check("choosing Bagnon switches", has(text, "Bert Stone (Mage alt)") and not has(text, "Cleo"), text)
	check("so can the game", choose("The game"), "")
	text = storageText()
	check("choosing the game switches", not has(text, "Bert Stone") and not has(text, "Cleo"), text)
	check("and back to automatic", choose("Automatic: Baganator") and SagestoneDB.bags == nil, SagestoneDB.bags)
elseif which == "bagnon" then
	check("own bags and bank, without mail or gear", has(text, "Bags of Anna Bright (this character): Hearthstone, Purple Lotus x40\n") and has(text, "Bank of Anna Bright (this character): Purple Lotus x7\n"), text)
	check("alts", has(text, "Bags of Bert Stone (Mage alt): Purple Lotus x11\nBank of Bert Stone (Mage alt): item 77 x2"), text)
	check("other rulesets are marked", has(text, "Dora Far (Mage alt, another realm)"), text)
	check("no guild or shared bank", not has(text, "Guild") and not has(text, "x500") and not has(text, "x99"), text)
	local _, offered = choose()
	check("Baganator is offered as not loaded", offered["Baganator (not loaded)"] == false and offered["Bagnon"] == true, "")
	SagestoneDB.bags = "baganator"
	check("a choice that isn't loaded falls back", has(storageText(), "Bert Stone"), "")
	SagestoneDB.bags = nil
	run(21)
	check("names it doesn't know are asked for", requested == 1, requested)
elseif which == "none" or which == "prices" then
	check("own bags without any bag addon", has(text, "Bags of Anna Bright (this character): Broken Tooth x5") and has(text, "unknown without Baganator or Bagnon") and not has(text, "Bank of"), text)
end

-- The button.
local function sagestone(parent) for _, c in ipairs(parent.children) do if c.kind == "Button" and c.scripts.OnClick and c.scripts.OnEnter and c.w <= 20 and c.scripts.OnLeave then return c end end end
local window, button
if which == "baganator" or which == "both" then
	listener({regionType = "ButtonFrame", region = bagWindow, tags = {"backpack"}})
	bagWindow:Show()
	run(1)
	window, button = bagWindow, sagestone(bagWindow)
	check("button left of Sort and Transfer", button and button.point and button.point[2] == transfer, button and button.point and button.point[2])
elseif which == "bagnon" then
	window = bagnonWindow
	window:Show()
	button = Bagnon.Inventory.MenuButtons[1](window)
	check("button in Bagnon's row", button and button == Bagnon.Inventory.MenuButtons[1](window), button)
else
	window = ContainerFrameCombinedBags
	window:Show()
	button = sagestone(BagItemAutoSortButton)
	check("button with the game's own bags", button ~= nil, button)
end

local function list()
	local found = {}
	for _, f in ipairs(all) do if f.item and f.why and f:IsVisible() then found[f.item.id] = {f.item.group, f.why.text, f.name.text} end end
	return found
end
local function openKeep() for _, f in ipairs(all) do if f.key == "keep" and f.sign then f.scripts.OnClick(f) end end end

button.scripts.OnClick(button, "LeftButton")
check("the list opens", SagestoneCleanup and SagestoneCleanup:IsVisible(), "")
check("keep starts closed", list()[6948] == nil, "")
local early = list()
if which ~= "bagnon" then check("nothing is called safe to destroy before the quests are read", early[2][1] == "ask", early[2][1]) end
openKeep()
run(30)
SagestoneCleanup.scripts.OnUpdate(SagestoneCleanup, 1)
local l = list()
check("asks you to open an unread profession", l[4][1] == "ask" and has(l[4][2], "Open Blacksmithing"), l[4][2])
fire("TRADE_SKILL_LIST_UPDATE")
run(2)
fire("BAG_UPDATE_DELAYED")
l = list()
if which == "prices" then
	local function shown(id) for _, f in ipairs(all) do if f.item and f.total and f:IsVisible() and f.item.id == id then return f.total.text, f.item.price end end end
	check("a stack's value", shown(5) == "120g" and has(select(2, shown(5)), "about 3g each (Auctionator, seen 3 days ago)"), tostring(shown(5)) .. " " .. tostring(select(2, shown(5))))
	check("TSM fills in what Auctionator doesn't know", shown(6) == "99g" and has(select(2, shown(6)), "(TradeSkillMaster)"), shown(6))
	check("not worth the auction house", l[8][1] == "sell" and l[8][2] == "Vendors pay about as much", l[8][1] .. " " .. l[8][2])
	check("worth more than a vendor pays", l[11][1] == "auction" and has(l[11][2], "worth more here"), l[11][1] .. " " .. l[11][2])
	check("soulbound things have no price", shown(9) == "1s" and select(2, shown(9)) == nil, shown(9))
	local heads = ""
	for _, f in ipairs(all) do if f.key and f.sign and f:IsVisible() then heads = heads .. f.text.text .. "\n" end end
	check("each group's total", has(heads, "Try the auction house (5): about 223g"), heads)
	check("TSM alone can be picked", choose("TradeSkillMaster"), "")
	fire("BAG_UPDATE_DELAYED")
	check("and is used alone", shown(5) == "160g" and list()[8][1] == "auction", shown(5))
	check("prices can be turned off", choose("Don't use prices"), "")
	fire("BAG_UPDATE_DELAYED")
	check("then nothing changes places", shown(5) == "" and list()[8][1] == "auction", shown(5))
	check("automatic again", choose("Automatic: Auctionator, then TradeSkillMaster"), "")

	-- Crafting: 20 of a thing that needs 2 bars and 1 lotus each, with 20 bars and 40 lotus here.
	RECIPES[902] = {name = "Elixir", learned = true, uses = 4}
	ITEMS[20] = {"Elixir", 1, 0, "", 50, 40, 10}
	local simple = C_TradeSkillUI.GetRecipeSchematic
	C_TradeSkillUI.GetRecipeSchematic = function(id)
		if id ~= 902 then return simple(id) end
		local function slot(item, n) return {reagents = {{itemID = item}}, quantityRequired = n, reagentType = 1} end
		return {name = "Elixir", icon = 0, outputItemID = 20, quantityMin = 1, quantityMax = 1, reagentSlotSchematics = {slot(4, 2), slot(5, 3), slot(8925, 1)}}
	end
	SagestoneCleanup:Hide()
	local row = CreateFrame("Button", nil, UIParent)
	row.GetElementData = function() return {recipeInfo = {recipeID = 902}} end
	GetMouseFoci = function() return {row} end
	Sagestone_AskHovered()
	for _, f in ipairs(all) do if f.kind == "EditBox" and f.template == "InputBoxTemplate" then f:SetText("20") end end
	local words = {}
	for _, f in ipairs(all) do if f.kind == "fs" and f:IsVisible() then words[#words + 1] = f.text end end
	words = table.concat(words, "\n")
	check("what crafting costs", has(words, "Missing materials: about 41g, plus what vendors sell. Buying all 20 finished: about 400g. Crafting is cheaper."), words)
	check("and how old that is", has(words, "Prices from Auctionator, the oldest seen 3 days ago."), words)
	check("what each material costs", has(words, "7 from your bank; about 39g to buy"), words)
	local big
	for _, f in ipairs(all) do if f.texture and f.w == 38 and f:IsVisible() then big = f.texture end end
	check("the icon of what you're making", big == 1, big)
	SagestoneFrame:Hide()
	Sagestone_CleanUp()
	l = list()
end
local expected = {
	[6948] = "keep", [1] = "sell", [2] = "destroy", [3] = "keep", [4] = "keep", [5] = "auction", [6] = "auction", [7] = "keep", [8] = "auction",
	[9] = "sell", [10] = "ask", [11] = "sell", [12] = "keep", [13] = "auction", [14] = "auction", [15] = "keep", [16] = "ask", [17] = "destroy", [18] = "ask", [19] = "keep",
}
if which == "prices" then expected[8], expected[11] = "sell", "auction" end
for id, group in pairs(expected) do
	if not (l[id] and l[id][1] == group) then check(ITEMS[id][1] .. " -> " .. group, false, l[id] and l[id][1] .. ", " .. l[id][2]) end
end
if which == "none" then for id in pairs(expected) do print(string.format("      %-9s %-28s %s", l[id][1], l[id][3], l[id][2])) end end
check("stacks are one row", has(l[5][3], "x40 (2 slots)"), l[5][3])
local summary
for _, f in ipairs(all) do if f.kind == "fs" and f:IsVisible() and f.text:find("to free") then summary = f.text end end
check("counts slots", summary == "11 slots to free.", summary)

local function marked() local n, alpha = 0, nil for _, f in ipairs(all) do if f.sides and f:IsVisible() then n, alpha = n + 1, f.alpha end end return n, alpha end
if window ~= ContainerFrameCombinedBags then
	check("only your own items get a border", marked() == 1, marked())
	for _, f in ipairs(all) do if f.item and f.why and f:IsVisible() and f.item.id == 9 then f.scripts.OnEnter(f) end end
	check("pointing at a row dims the others", select(2, marked()) < 1, select(2, marked()))
end

for _, f in ipairs(all) do if f.kind == "Button" and type(f.text) == "string" and f.text:find("^Ask Sagestone about") and f:IsVisible() then f.scripts.OnClick(f) end end
for _, f in ipairs(all) do if f.kind == "EditBox" and f.text:find("What should I do with these 3 items from my bags?", 1, true) then copied = f.text end end
check("asks about every unclear item", has(copied, "Close Helm") and has(copied, "Odd Trinket") and has(copied, "Unknown Orb") and not has(copied, "ID 1,"), copied)
check("and sends finished quests for the unknown one", has(copied, "every quest I have completed: 501"), copied)

do
	local send, edit
	for _, f in ipairs(all) do
		if f.kind == "Button" and f.text == "Send" then send = f end
	end
	-- What is copied for Claude is in a box of its own, so find the one you type in by what it does.
	for _, f in ipairs(all) do
		if f.kind == "EditBox" and f.scripts.OnTextChanged and f.scripts.OnEnterPressed then
			local was = f.text
			f:SetText("why?")
			local with = send.enabled
			f:SetText(" \n ")
			if with ~= send.enabled then edit = f end
			f:SetText(was)
		end
	end
	edit:SetText("why?")
	local with = send.enabled
	edit:SetText("")
	local without = send.enabled
	edit:SetText("  ")
	check("Send is off until there's something to send", with == true and without == false and send.enabled == false, tostring(with) .. tostring(without))
	local function asks(text)
		edit:SetText(text)
		send.scripts.OnClick(send)
		for _, f in ipairs(all) do if f.kind == "EditBox" and f.text:find("[[WOWASK", 1, true) and has(f.text, "Linked quest") then return f.text end end
	end
	local body = asks("|Hquest:511:24|h[The Middle]|h what is the whole chain?") or ""
	check("a quest's chain comes with levels", has(body, "1. The Start, level 20, I have NOT done it yet\n2. The Middle, level 24, I have NOT done it yet (the linked quest)\n3. The End, I have NOT"), body)
	check("and ends", not has(body, "\n4. "), body)
	body = asks("|Hquest:501:24|h[Letter Home]|h and this?") or ""
	check("a quest on its own has none", has(body, "Letter Home") and not has(body, "Quest chain"), body)
	edit:SetText("")
end

window:Hide()
SagestoneCleanup.scripts.OnUpdate(SagestoneCleanup, 1)
check("it closes with the bags, borders too", not SagestoneCleanup:IsShown() and marked() == 0, "")
SlashCmdList.SAGESTONE("clean")
check("/ss clean works without a bag window", SagestoneCleanup:IsShown(), "")

-- Keys from before the addon was renamed.
local binds, saves = {["CTRL-X"] = "ASKCLAUDE_HOVER", ["ALT-Q"] = "ASKCLAUDE_OPEN", ["ALT-W"] = "SAGESTONE_OPEN"}, 0
function GetBindingKey(what) for key, name in pairs(binds) do if name == what then return key end end end
function SetBinding(key, what) binds[key] = what return true end
function GetCurrentBindingSet() return 1 end
function SaveBindings() saves = saves + 1 end
for _, l in ipairs(first) do l[2]() end
check("an old key is moved", binds["CTRL-X"] == "SAGESTONE_HOVER" and saves == 1, saves)
check("a key you set since stays", binds["ALT-W"] == "SAGESTONE_OPEN" and binds["ALT-Q"] == "ASKCLAUDE_OPEN", "")
os.exit(failures == 0 and 0 or 1)
