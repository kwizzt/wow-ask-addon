-- Sagestone: builds a marked block of text for you to copy. The Sagestone app
-- answers it over the game. It never touches the network or the clipboard itself.

BINDING_NAME_SAGESTONE_HOVER = "Ask about item, quest or recipe, or type"
BINDING_NAME_SAGESTONE_OPEN = "Type a question"

local HOVER_QUESTION = "What is this item for, and can I safely destroy or sell it? If it is left over from a quest, use the quest check below."
local GEAR_QUESTION = "Is this an upgrade for any of my equipment sets? Give one verdict for each set heading under the item, with what I'd gain and lose."
local WORN_QUESTION = "Is this an upgrade over what I'm wearing? Say what I'd gain and lose."
local LINKED_ITEM_QUESTION = "What is this item, and is it worth getting for me?"
local MY_QUEST_QUESTION = "What do I do next for this quest, and which reward should I pick?"
local LINKED_QUEST_QUESTION = "What is this quest, and is it worth doing for me?"
local OTHER_QUESTION = "What is this, and is it useful to me?"
local MAX_LINKS = 5
local MAX_STORED = 200 -- different items listed for each bag or bank list

---------------------------------------------------------------------------
-- Text helpers
---------------------------------------------------------------------------
local function usable(v)
	if v == nil then return false end
	if issecretvalue and issecretvalue(v) then return false end
	return type(v) == "string" and v ~= ""
end

local function plain(s)
	if not usable(s) then return "" end
	s = s:gsub("|H.-|h(.-)|h", "%1")
	s = s:gsub("|c%x%x%x%x%x%x%x%x", ""):gsub("|cn.-:", ""):gsub("|r", "")
	s = s:gsub("|T.-|t", ""):gsub("|A.-|a", ""):gsub("|n", "\n")
	s = s:gsub("|", "/"):gsub("\r", "")
	-- Nothing inside the block may look like one of our markers.
	s = s:gsub("%[%[", "["):gsub("%]%]", "]")
	return s
end

local function trim(s)
	return (s:gsub("^%s+", ""):gsub("%s+$", ""))
end

local function sum(s)
	local h = 7
	for i = 1, #s do h = (h * 31 + s:byte(i)) % 65521 end
	return h
end

local function checksum(s) return string.format("%04x", sum(s)) end

local function try(fn, ...)
	if type(fn) ~= "function" then return nil end
	local ok, a, b, c, d, e, f = pcall(fn, ...)
	if ok then return a, b, c, d, e, f end
end

local function newID()
	SagestoneDB.count = ((SagestoneDB.count or 0) + 1) % 1000
	return string.format("%d%03d", time(), SagestoneDB.count)
end

local function wrap(id, body)
	body = trim(body)
	return string.format("[[WOWASK:v1:%s:%d:%s]]\n%s\n[[/WOWASK]]", id, #body, checksum(body), body)
end

---------------------------------------------------------------------------
-- Game information
---------------------------------------------------------------------------
local function tooltipText(link)
	local data = C_TooltipInfo and try(C_TooltipInfo.GetHyperlink, link)
	local out = {}
	if data and data.lines then
		for _, line in ipairs(data.lines) do
			local left, right = trim(plain(line.leftText)), trim(plain(line.rightText))
			if left ~= "" or right ~= "" then
				out[#out + 1] = right ~= "" and (left .. "  " .. right) or left
			end
		end
	end
	return table.concat(out, "\n")
end

-- Weapons compare against both hands, since a two-hander replaces both.
local HANDS = {16, 17}
local SLOTS = {
	INVTYPE_HEAD = {1}, INVTYPE_NECK = {2}, INVTYPE_SHOULDER = {3}, INVTYPE_CHEST = {5},
	INVTYPE_ROBE = {5}, INVTYPE_WAIST = {6}, INVTYPE_LEGS = {7}, INVTYPE_FEET = {8},
	INVTYPE_WRIST = {9}, INVTYPE_HAND = {10}, INVTYPE_FINGER = {11, 12},
	INVTYPE_TRINKET = {13, 14}, INVTYPE_CLOAK = {15}, INVTYPE_WEAPON = HANDS,
	INVTYPE_2HWEAPON = HANDS, INVTYPE_WEAPONMAINHAND = HANDS, INVTYPE_WEAPONOFFHAND = HANDS,
	INVTYPE_SHIELD = HANDS, INVTYPE_HOLDABLE = HANDS, INVTYPE_RANGED = {18},
	INVTYPE_RANGEDRIGHT = {18}, INVTYPE_THROWN = {18}, INVTYPE_RELIC = {18},
}

local function slotsFor(link)
	local instant = (C_Item and C_Item.GetItemInfoInstant) or GetItemInfoInstant
	local _, _, _, equipLoc = try(instant, link)
	return SLOTS[equipLoc or ""]
end

local function idOf(link) return usable(link) and tonumber(link:match("item:(%d+)")) or nil end

---------------------------------------------------------------------------
-- Auction prices, as Auctionator or TradeSkillMaster last saw them
---------------------------------------------------------------------------
local priceOf, money, priceAge, priceNote, addPriceChoices -- used further down

do
-- Each gives the price of one in copper, and how many days old that is if known.
local PRICES = {
	{key = "auctionator", name = "Auctionator",
		here = function()
			local api = Auctionator and Auctionator.API and Auctionator.API.v1
			return api and type(api.GetAuctionPriceByItemID) == "function"
		end,
		read = function(id, link)
			local api = Auctionator.API.v1
			-- By link first: gear of one name can have different stats.
			local price = link and slotsFor(link) and try(api.GetAuctionPriceByItemLink, "Sagestone", link)
			return price or try(api.GetAuctionPriceByItemID, "Sagestone", id), try(api.GetAuctionAgeByItemID, "Sagestone", id)
		end},
	{key = "tsm", name = "TradeSkillMaster",
		here = function() return TSM_API and type(TSM_API.GetCustomPriceValue) == "function" end,
		read = function(id, link)
			local item = link and slotsFor(link) and try(TSM_API.ToItemString, link)
			local wanted = "first(DBRecent, DBMinBuyout, DBMarket)"
			return usable(item) and try(TSM_API.GetCustomPriceValue, wanted, item) or try(TSM_API.GetCustomPriceValue, wanted, "i:" .. id)
		end},
}

-- Price in copper, days, and where it is from. Automatic asks each addon until one knows.
function priceOf(id, link)
	if SagestoneDB.prices == "none" then return end
	local chosen
	for _, source in ipairs(PRICES) do
		if source.key == SagestoneDB.prices and source.here() then chosen = source end
	end
	for _, source in ipairs(PRICES) do
		if (not chosen or chosen == source) and source.here() then
			local price, days = source.read(id, link)
			if type(price) == "number" and price > 0 then return price, type(days) == "number" and days or nil, source.name end
		end
	end
end

function money(copper)
	copper = math.floor(copper + 0.5)
	local gold, silver = math.floor(copper / 10000), math.floor(copper / 100) % 100
	if gold >= 100 or gold > 0 and silver == 0 then return gold .. "g" end
	if gold > 0 then return gold .. "g " .. silver .. "s" end
	if silver > 0 then return silver .. "s" end
	return copper .. "c"
end

function priceAge(days) return days == 0 and "seen today" or days == 1 and "seen yesterday" or "seen " .. days .. " days ago" end

-- One line about what an item sells for, or nil if no addon knows.
function priceNote(id, link)
	local price, days, from = priceOf(id, link)
	if not price then return nil end
	local note = "Auction house price: about " .. money(price) .. " each (" .. from .. (days and ", " .. priceAge(days) or "") .. ")."
	local facts = {pcall(C_Item.GetItemInfo, link or id)}
	local vendor = facts[1] and facts[12]
	return note .. (type(vendor) == "number" and vendor > 0 and " Vendors pay " .. money(vendor) .. " each." or "")
end

function addPriceChoices(root)
	root:CreateTitle("Auction prices from")
	local names = {}
	for _, source in ipairs(PRICES) do if source.here() then names[#names + 1] = source.name end end
	root:CreateRadio("Automatic: " .. (names[1] and table.concat(names, ", then ") or "none loaded"),
		function() return SagestoneDB.prices == nil end, function() SagestoneDB.prices = nil end)
	for _, source in ipairs(PRICES) do
		local here = source.here() and true or false
		root:CreateRadio(source.name .. (here and "" or " (not loaded)"), function() return SagestoneDB.prices == source.key end,
			function() SagestoneDB.prices = source.key end):SetEnabled(here)
	end
	root:CreateRadio("Don't use prices", function() return SagestoneDB.prices == "none" end, function() SagestoneDB.prices = "none" end)
end
end

---------------------------------------------------------------------------
-- Which quests use an item (from QuestieDB, which Questie installs)
---------------------------------------------------------------------------
local questDB
local questsByItem, indexReady = {}, false

local function field(kind, id, key) return try(questDB[kind].Get, id, key) end

local function linkQuest(item, quest, how)
	if type(item) ~= "number" or item <= 0 then return end
	questsByItem[item] = questsByItem[item] or {}
	questsByItem[item][quest] = questsByItem[item][quest] or how
end

local function eachOf(list, fn)
	if type(list) == "table" then for _, v in pairs(list) do fn(v) end end
end

local function indexQuest(id)
	local objectives = field("Quest", id, "objectives")
	eachOf(type(objectives) == "table" and objectives[3], function(o)
		if type(o) == "table" then linkQuest(o[1], id, "asks for it") end
	end)
	linkQuest(field("Quest", id, "sourceItemId"), id, "gives it to you")
	eachOf(field("Quest", id, "requiredSourceItems"), function(item) linkQuest(item, id, "uses it") end)
	local startedBy = field("Quest", id, "startedBy")
	eachOf(type(startedBy) == "table" and startedBy[3], function(item) linkQuest(item, id, "starts from it") end)
	eachOf(field("Quest", id, "extraObjectives"), function(extra)
		eachOf(type(extra) == "table" and extra[5], function(ref)
			if type(ref) == "table" and ref[1] == "item" then linkQuest(ref[2], id, "uses it") end
		end)
	end)
end

-- Reads every quest once, a few milliseconds per frame, so the game doesn't stutter.
local function buildQuestIndex()
	if GetLibQuestieDB then questDB = try(GetLibQuestieDB, 6, "Sagestone") else questDB = LibQuestieDB end
	local ids = questDB and questDB.Quest and questDB.Item and try(questDB.Quest.GetAllIds)
	if type(ids) ~= "table" then questDB = nil return end
	local at = 1
	local function step()
		local stop = debugprofilestop() + 3
		while ids[at] do
			indexQuest(ids[at])
			at = at + 1
			if debugprofilestop() > stop then break end
		end
		if ids[at] then C_Timer.After(0, step) else indexReady = true end
	end
	step()
end

local function isDone(id) return try(C_QuestLog and C_QuestLog.IsQuestFlaggedCompleted, id) == true end

local function inMask(mask, bit)
	if type(mask) ~= "number" or mask == 0 or not bit then return true end
	return mask % (2 * bit) >= bit -- plain arithmetic: these masks pass 32 bits
end

-- log | done | closed (can't be taken any more) | other (not your race or class) | repeat | open
local function questState(id, log)
	if log[id] then return "log" end
	local flags = field("Quest", id, "specialFlags")
	local repeatable = type(flags) == "number" and flags % 2 == 1
	if not repeatable and isDone(id) then return "done" end
	local _, _, raceID = try(UnitRace, "player")
	local _, _, classID = try(UnitClass, "player")
	local races = questDB.Enum and questDB.Enum.raceMaskById
	if not inMask(field("Quest", id, "requiredRaces"), races and raceID and races[raceID])
		or not inMask(field("Quest", id, "requiredClasses"), classID and 2 ^ (classID - 1)) then
		return "other"
	end
	local closed = false
	eachOf(field("Quest", id, "exclusiveTo"), function(q) closed = closed or isDone(q) end)
	if closed then return "closed" end
	return repeatable and "repeat" or "open"
end

local STATE_TEXT = {
	log = "in my quest log now", done = "I have completed it", closed = "no longer available to me",
	other = "not for my race or class", ["repeat"] = "repeatable turn-in", open = "I have NOT done it yet",
}

local function readQuestLog()
	local log = {}
	for i = 1, try(C_QuestLog and C_QuestLog.GetNumQuestLogEntries) or 0 do
		local info = try(C_QuestLog.GetInfo, i)
		if type(info) == "table" and not info.isHeader and info.questID then
			log[info.questID] = usable(info.title) and plain(info.title) or "?"
		end
	end
	return log
end

-- Your quest log with every objective, read once for as many items as you like.
local function readObjectives()
	local all = {log = readQuestLog()}
	for quest, title in pairs(all.log) do
		for _, o in ipairs(try(C_QuestLog.GetQuestObjectives, quest) or {}) do
			if usable(o.text) then all[#all + 1] = {quest = quest, title = title, text = plain(o.text)} end
		end
	end
	return all
end

-- Returns a one-line verdict, the lines that explain it, whether nothing is known, and in one word:
-- keep | repeat | done (a quest-only item no quest needs) | unneeded | unknown
local function questCheck(id, itemName, classID, objectives)
	objectives = objectives or readObjectives()
	local log, lines = objectives.log, {}
	local has, total = {}, 0
	-- The quest log itself comes first: it also covers quests the database lacks.
	for _, o in ipairs(objectives) do
		if itemName ~= "" and o.text:lower():find(itemName:lower(), 1, true) then
			has.log = o.title
			lines[#lines + 1] = string.format("- %s (quest %d): %s, in my quest log now", o.title, o.quest, o.text)
		end
	end
	if questDB and indexReady then
		local found = {}
		for quest, how in pairs(questsByItem[id] or {}) do found[quest] = how end
		eachOf(field("Item", id, "relatedQuests"), function(q) found[q] = found[q] or "is related to it" end)
		local starts = field("Item", id, "startQuest")
		if type(starts) == "number" and starts > 0 then found[starts] = found[starts] or "starts from it" end
		local order = {}
		for quest in pairs(found) do order[#order + 1] = quest end
		table.sort(order)
		for _, quest in ipairs(order) do
			local state = questState(quest, log)
			local name = field("Quest", quest, "name")
			name = usable(name) and plain(name) or "?"
			has[state], total = has[state] or name, total + 1
			if total <= 15 then
				lines[#lines + 1] = string.format("- %s (quest %d) %s: %s", name, quest, found[quest], STATE_TEXT[state])
			end
		end
	end

	local verdict
	if has.log then
		verdict = "KEEP. A quest in your log uses it: " .. has.log .. "."
	elseif has.open then
		verdict = "KEEP. You haven't done a quest that uses it: " .. has.open .. "."
	elseif has["repeat"] then
		verdict = "OPTIONAL. Only a repeatable turn-in still uses it: " .. has["repeat"] .. "."
	elseif total > 0 and classID == 12 then
		verdict = "PROBABLY SAFE TO DESTROY. Every known quest that uses it is finished or not available to you."
	elseif total > 0 then
		verdict = "No quest needs it any more, but it isn't a quest-only item, so it may have other uses or be worth selling."
	elseif not questDB then
		verdict = "UNKNOWN. Questie's database isn't loaded."
	elseif not indexReady then
		verdict = "UNKNOWN. Still reading Questie's database; try again in a few seconds."
	else
		verdict = "UNKNOWN. Questie's database has no quest for it."
	end
	local word = (has.log or has.open) and "keep" or has["repeat"] and "repeat"
		or total > 0 and (classID == 12 and "done" or "unneeded") or "unknown"
	return verdict, lines, total == 0 and not has.log, word, has.log or has.open
end

local function completedIDs()
	local ids = try(C_QuestLog and C_QuestLog.GetAllCompletedQuestIDs)
	if type(ids) ~= "table" or #ids == 0 then return nil end
	table.sort(ids)
	return table.concat(ids, " ", 1, math.min(#ids, 2000))
end

local quickCheck -- the verdict for the window, set while a question is built
local fromChat = false -- whether the question is about a link someone posted, not something you own

local function describeQuestUse(link, id, parts)
	local instant = (C_Item and C_Item.GetItemInfoInstant) or GetItemInfoInstant
	local _, _, _, _, _, classID = try(instant, link)
	local name = try(C_Item and C_Item.GetItemNameByID, id)
	local verdict, lines, unknown = questCheck(id, usable(name) and plain(name) or "", classID)
	if fromChat then
		-- Keeping or destroying it isn't your problem, but a quest of yours wanting it is good to know.
		local wanted = verdict:match("^KEEP%. (.*)")
		if not wanted then return end
		verdict, unknown = "USEFUL. " .. wanted, false
	end
	quickCheck = verdict
	parts[#parts + 1] = "\nQuest check by the addon: " .. verdict
	if #lines > 0 then parts[#parts + 1] = table.concat(lines, "\n") end
	if unknown then
		local ids = completedIDs()
		if ids then
			parts[#parts + 1] = "If you find which quest it belongs to, these are the IDs of every quest I have completed: " .. ids
		end
	end
end

-- Lines other addons put on the tooltip you hovered, such as Questie's.
local hovered
local function hoverNotes(id, base, parts)
	if not (hovered and hovered.id == id) then return end
	local extra = {}
	for _, line in ipairs(hovered.lines) do
		if #extra < 12 and not base:find(line, 1, true) then extra[#extra + 1] = line end
	end
	if #extra > 0 then parts[#parts + 1] = "Also on the tooltip:\n" .. table.concat(extra, "\n") end
end

-- The game's own equipment sets: {name = ..., items = {[slot] = itemID}}
local function equipmentSets()
	local sets = {}
	if not C_EquipmentSet then return sets end
	for _, setID in ipairs(try(C_EquipmentSet.GetEquipmentSetIDs) or {}) do
		local name, icon = try(C_EquipmentSet.GetEquipmentSetInfo, setID)
		local ids = try(C_EquipmentSet.GetItemIDs, setID)
		if usable(name) and type(ids) == "table" then
			local items = {}
			for slot, id in pairs(ids) do
				-- 0, 1 and negative values mean an empty or ignored slot.
				if type(id) == "number" and id > 1 then items[slot] = id end
			end
			sets[#sets + 1] = {name = plain(name), icon = icon, items = items}
		end
	end
	return sets
end

-- Whether to compare gear with a set. Until you choose, sets with only a few items are left out.
local function isCompared(set)
	local choice = SagestoneDB.sets and SagestoneDB.sets[set.name]
	if choice ~= nil then return choice end
	local count = 0
	for _ in pairs(set.items) do count = count + 1 end
	return count >= 8
end

local function comparedSets()
	local out = {}
	for _, set in ipairs(equipmentSets()) do
		if isCompared(set) then out[#out + 1] = set end
	end
	return out
end

-- Sets that use the same items in these slots get one verdict together, such as "Ret, Fishing".
local function groupSets(slots)
	local groups, byItems = {}, {}
	for _, set in ipairs(comparedSets()) do
		local key = ""
		for _, slot in ipairs(slots) do key = key .. (set.items[slot] or "-") .. " " end
		if byItems[key] then
			byItems[key].name = byItems[key].name .. ", " .. set.name
		else
			byItems[key] = {name = set.name, items = set.items}
			groups[#groups + 1] = byItems[key]
		end
	end
	return groups
end

-- Find your own copy, so enchants and random stats are included.
local function ownedLink(id)
	for slot = 1, 18 do
		local link = try(GetInventoryItemLink, "player", slot)
		if idOf(link) == id then return link, true end
	end
	if C_Container then
		for bag = 0, 5 do
			for slot = 1, try(C_Container.GetContainerNumSlots, bag) or 0 do
				local link = try(C_Container.GetContainerItemLink, bag, slot)
				if idOf(link) == id then return link, true end
			end
		end
	end
	return "item:" .. id, false
end

-- What each set and you yourself use in these slots. covered: item ID -> the set already described with it
local function compareGear(id, slots, parts, covered)
	for _, set in ipairs(groupSets(slots)) do
		local found = false
		for _, slot in ipairs(slots) do
			local current = set.items[slot]
			if current then
				found = true
				local head = "\nEquipment set \"" .. set.name .. "\" uses here: "
				if current == id then
					parts[#parts + 1] = head .. "this same item"
				elseif covered[current] then
					parts[#parts + 1] = head .. "the same item as set \"" .. covered[current] .. "\""
				else
					local own, exact = ownedLink(current)
					parts[#parts + 1] = head .. "\n" .. tooltipText(own)
						.. (exact and "" or "\n(Not on you now, so enchants or random stats may be missing.)")
					covered[current] = set.name
				end
			end
		end
		if not found then
			parts[#parts + 1] = "\nEquipment set \"" .. set.name .. "\" has nothing in that slot."
		end
	end
	for _, slot in ipairs(slots) do
		local worn = try(GetInventoryItemLink, "player", slot)
		local wornID = idOf(worn)
		if wornID and wornID ~= id and not covered[wornID] then
			parts[#parts + 1] = "\nCurrently equipped in that slot:\n" .. tooltipText(worn)
		end
	end
end

local function describeItem(link, parts)
	local id = idOf(link)
	local text = tooltipText(link)
	parts[#parts + 1] = "\nLinked item (ID " .. (id or "?") .. "):\n" .. text
	if id then hoverNotes(id, text, parts) end
	if id then parts[#parts + 1] = priceNote(id, link) end
	local slots = slotsFor(link)
	if not slots then
		if id then describeQuestUse(link, id, parts) end
		return
	end
	compareGear(id, slots, parts, {})
end

---------------------------------------------------------------------------
-- Bags and banks of all your characters, as your bag addon last saw them
---------------------------------------------------------------------------
local function eachItem(containers, fn)
	for _, bag in pairs(type(containers) == "table" and containers or {}) do
		for _, slot in pairs(type(bag) == "table" and (bag.slots or bag) or {}) do
			local id = type(slot) == "table" and slot.itemID
			if id then fn(id, slot.itemCount or 1, slot.itemLink) end
		end
	end
end

local function countItems(containers)
	local counts, names, order = {}, {}, {}
	eachItem(containers, function(id, count, link)
		if not counts[id] then
			local name = usable(link) and plain(link):match("%[(.-)%]")
			name = name or try(C_Item and C_Item.GetItemNameByID, id)
			counts[id], names[id] = 0, usable(name) and plain(name) or ("item " .. id)
			order[#order + 1] = id
		end
		counts[id] = counts[id] + count
	end)
	table.sort(order, function(a, b) return names[a] < names[b] end)
	local out = {}
	for i, id in ipairs(order) do
		if i > MAX_STORED then
			out[#out + 1] = (#order - MAX_STORED) .. " more not listed"
			break
		end
		out[#out + 1] = names[id] .. (counts[id] > 1 and (" x" .. counts[id]) or "")
	end
	return #out > 0 and table.concat(out, ", ") or "nothing recorded"
end

-- {name = "Anna (this character)" or "Bert (Mage alt)", bags = ..., bank = ...}, this one first,
-- and what is missing, if anything.
local characters
local addBagChoices, loadBagnonNames, myName, bagnonAddon -- also used further down
local LAST_BAG = NUM_TOTAL_EQUIPPED_BAG_SLOTS or 5

do
-- What to call another character, after its class and where it is.
local function altName(name, token, otherRealm, otherFaction)
	local class = LOCALIZED_CLASS_NAMES_MALE and LOCALIZED_CLASS_NAMES_MALE[token] or token
	return name .. " (" .. class .. " alt" .. (otherRealm and ", another realm" or otherFaction and ", other faction" or "") .. ")"
end

-- Baganator keeps its data in Syndicator. Only its public functions are used.
local function syndicatorCharacters()
	local api = Syndicator.API
	local current = try(api.GetCurrentCharacter)
	local mine = current and try(api.GetByCharacterFullName, current)
	if type(mine) ~= "table" then return nil, "not available yet" end
	local function add(list, record, name)
		local tabs = type(record.bankTabs) == "table" and next(record.bankTabs) and record.bankTabs
		list[#list + 1] = {name = name, bags = record.bags, bank = tabs or record.bank}
	end
	local function called(info) return usable(info.character) and plain(info.character) or "Unnamed" end
	local list, here = {}, mine.details or {}
	add(list, mine, called(here) .. " (this character)")

	local keys = try(api.GetAllCharacters) or {}
	table.sort(keys)
	for _, key in ipairs(keys) do
		local record = key ~= current and try(api.GetByCharacterFullName, key)
		local info = type(record) == "table" and record.details
		-- Characters you hid in Baganator stay out.
		if type(info) == "table" and not (type(info.show) == "table" and info.show.inventory == false) then
			add(list, record, altName(called(info), info.className or "?", info.realmNormalized ~= here.realmNormalized, info.faction ~= here.faction))
		end
	end
	return list
end

function myName()
	local name, surname = try(UnitFullName, "player")
	if not usable(name) then return "Unnamed" end
	return plain(name) .. (usable(surname) and " " .. plain(surname) or "")
end

-- Bagnon keeps its data in BrotherBags[realm][character][bag].items[slot], each one
-- "item ID" or "item link numbers;count". On Forever a "realm" is a ruleset, such as PvE.
function bagnonAddon() return Bagnon or Bagnonium end

local function bagnonSlots(record)
	local bags, bank = {}, {}
	for index, bag in pairs(record) do
		if type(index) == "number" and type(bag) == "table" and type(bag.items) == "table" then
			local slots = {}
			for slot, text in pairs(bag.items) do
				local id = tonumber(tostring(text):match("^%d+"))
				if id then slots[slot] = {itemID = id, itemCount = tonumber(tostring(text):match(";(%d+)$")) or 1} end
			end
			-- -2 is the keyring; every other bag that isn't on you is in the bank.
			local list = (index == -2 or index >= 0 and index <= LAST_BAG) and bags or bank
			list[#list + 1] = slots
		end
	end
	return bags, bank
end

local function bagnonCharacters()
	local owner = bagnonAddon() and bagnonAddon().player
	local mine, name, list = type(owner) == "table" and owner.cache, myName(), {}
	local others, realm = {}, nil
	for place, characters in pairs(BrotherBags) do
		-- "account" is a shared bank, and names ending in * are guilds.
		for key, record in pairs(place ~= "account" and type(characters) == "table" and characters or {}) do
			if type(record) == "table" and type(key) == "string" and not key:find("%*$") then
				if record == mine or not mine and key == name then
					mine, realm = record, place
				elseif usable(record.class) then
					others[#others + 1] = {name = key, realm = place, record = record}
				end
			end
		end
	end
	if type(mine) ~= "table" then return nil, "not available yet" end
	local bags, bank = bagnonSlots(mine)
	list[1] = {name = name .. " (this character)", bags = bags, bank = bank}
	table.sort(others, function(a, b) return a.name < b.name end)
	for _, other in ipairs(others) do
		bags, bank = bagnonSlots(other.record)
		list[#list + 1] = {bags = bags, bank = bank,
			name = altName(plain(other.name), other.record.class, other.realm ~= realm, other.record.faction ~= mine.faction)}
	end
	return list
end

-- Without a bag addon: what is on you right now.
local function ownBags()
	local bags = {}
	for bag = 0, LAST_BAG do
		bags[bag + 1] = {}
		for slot = 1, try(C_Container and C_Container.GetContainerNumSlots, bag) or 0 do
			local info = try(C_Container.GetContainerItemInfo, bag, slot)
			if type(info) == "table" and info.itemID then
				bags[bag + 1][slot] = {itemID = info.itemID, itemCount = info.stackCount, itemLink = info.hyperlink}
			end
		end
	end
	return {{name = myName() .. " (this character)", bags = bags, live = true}},
		"My bank and other characters are unknown without Baganator or Bagnon."
end

local SOURCES = {
	{key = "baganator", name = "Baganator", here = function() return Syndicator and Syndicator.API and true or false end, read = syndicatorCharacters},
	{key = "bagnon", name = "Bagnon", here = function() return type(BrotherBags) == "table" and bagnonAddon() ~= nil end, read = bagnonCharacters},
	{key = "game", name = "The game (this character only)", here = function() return true end, read = ownBags},
}

-- The one you chose, if it is loaded, or else the first that is.
local function bagSource()
	local first
	for _, source in ipairs(SOURCES) do
		if source.here() then
			if source.key == SagestoneDB.bags then return source end
			first = first or source
		end
	end
	return first
end

-- The choice, for a menu of ours.
function addBagChoices(root)
	root:CreateTitle("Bags and banks from")
	local chosen = SagestoneDB.bags
	SagestoneDB.bags = nil
	local automatic = bagSource().name
	SagestoneDB.bags = chosen
	root:CreateRadio("Automatic: " .. automatic, function() return SagestoneDB.bags == nil end, function() SagestoneDB.bags = nil end)
	for _, source in ipairs(SOURCES) do
		local here = source.here()
		root:CreateRadio(source.name .. (here and "" or " (not loaded)"), function() return SagestoneDB.bags == source.key end,
			function() SagestoneDB.bags = source.key end):SetEnabled(here)
	end
end

-- Bagnon stores numbers only. Asking for the names early means the game has them when you need them.
function loadBagnonNames()
	if bagSource().key ~= "bagnon" then return end
	local ids, seen = {}, {}
	for _, who in ipairs(bagnonCharacters() or {}) do
		for _, place in ipairs({who.bags, who.bank}) do
			eachItem(place, function(id)
				if not seen[id] and not usable(try(C_Item.GetItemNameByID, id)) then ids[#ids + 1] = id end
				seen[id] = true
			end)
		end
	end
	local at = 0
	local function step()
		for _ = 1, 20 do
			at = at + 1
			if not ids[at] then return end
			try(C_Item.RequestLoadItemDataByID, ids[at])
		end
		C_Timer.After(0.2, step)
	end
	step()
end

function characters() return bagSource().read() end
end

-- One short line: where the item you asked about is.
local function whereIs(id)
	local list = characters()
	if not list then return end
	local out = {}
	for _, who in ipairs(list) do
		for _, place in ipairs({"bags", "bank"}) do
			local count = 0
			eachItem(who[place], function(item, n) if item == id then count = count + n end end)
			if who.live and place == "bank" then -- the game itself knows how many are in your own bank
				count = (try(C_Item.GetItemCount, id, true) or 0) - (try(C_Item.GetItemCount, id) or 0)
			end
			if count > 0 then out[#out + 1] = count .. " in " .. place .. " of " .. who.name end
		end
	end
	local name = try(C_Item and C_Item.GetItemNameByID, id)
	return "\nWhere I have " .. (usable(name) and plain(name) or "this item") .. ": " .. (#out > 0 and table.concat(out, ", ") or "nowhere in recorded bags or banks")
end

-- Who starts or ends a quest: {npcs, objects, items} becomes "Mistress Nagmara in Blackrock Depths".
local function whoIs(list)
	local out = {}
	if type(list) ~= "table" then return nil end
	local function place(zone, spawns)
		local name = type(zone) == "number" and zone > 0 and try(C_Map and C_Map.GetAreaInfo, zone)
		if not usable(name) then return "" end
		local at = type(spawns) == "table" and type(spawns[zone]) == "table" and spawns[zone][1]
		local x, y = type(at) == "table" and at[1], type(at) == "table" and at[2]
		return " in " .. plain(name) .. (x and y and x > 0 and string.format(" (%d, %d)", x, y) or "")
	end
	for kind, database in ipairs({"Npc", "Object", "Item"}) do
		eachOf(questDB[database] and list[kind], function(id)
			local name = field(database, id, "name")
			if #out < 3 and usable(name) then
				if kind == 3 then
					out[#out + 1] = "the item " .. plain(name)
				else
					out[#out + 1] = plain(name) .. place(field(database, id, "zoneID"), field(database, id, "spawns"))
				end
			end
		end)
	end
	return #out > 0 and table.concat(out, " or ") or nil
end

local function questName(id)
	local name = try(C_QuestLog and C_QuestLog.GetTitleForQuestID, id)
	if not usable(name) and questDB then name = field("Quest", id, "name") end
	return usable(name) and plain(name) or nil
end

-- The earlier quest that still has to be done, if there is one.
local function questBefore(id)
	local first, any = nil, false
	eachOf(field("Quest", id, "preQuestSingle"), function(q)
		if isDone(math.abs(q)) then any = true else first = first or math.abs(q) end
	end)
	if any then first = nil end -- one of these is enough
	eachOf(field("Quest", id, "preQuestGroup"), function(q)
		if q > 0 and not isDone(q) then first = first or q end
	end)
	return first
end

-- The quests before and after one, in order and with their levels, as far as Questie knows them. nil if it stands alone.
local MAX_CHAIN = 15 -- in each direction
local function questChain(id, log)
	local seen, chain = {[id] = true}, {id}
	-- Of quests that replace each other, the one that is or was yours.
	local function pick(list)
		local best, rank = nil, 0
		eachOf(list, function(q)
			q = type(q) == "number" and math.abs(q)
			if not q or seen[q] or not questName(q) then return end
			local state = questState(q, log)
			local r = (state == "done" or state == "log") and 3 or (state == "other" or state == "closed") and 1 or 2
			if r > rank or r == rank and q < best then best, rank = q, r end
		end)
		return best
	end
	local at = id
	for _ = 1, MAX_CHAIN do
		at = pick(field("Quest", at, "preQuestSingle")) or pick(field("Quest", at, "preQuestGroup"))
		if not at then break end
		seen[at] = true
		table.insert(chain, 1, at)
	end
	at = id
	for _ = 1, MAX_CHAIN do
		at = pick({field("Quest", at, "nextQuestInChain")})
		if not at then break end
		seen[at] = true
		chain[#chain + 1] = at
	end
	if #chain == 1 then return nil end
	local out = {"Quest chain, from Questie's database:"}
	for i, q in ipairs(chain) do
		local level = field("Quest", q, "questLevel")
		out[#out + 1] = string.format("%d. %s%s, %s%s", i, questName(q) or log[q] or "?", type(level) == "number" and level > 0 and ", level " .. level or "",
			STATE_TEXT[questState(q, log)], q == id and " (the linked quest)" or "")
	end
	return table.concat(out, "\n")
end

-- Returns the line for the box, and the same in a few words for Claude.
local function questStatus(id, log)
	local known = questDB and usable(field("Quest", id, "name"))
	if log[id] then
		local left, done, total = {}, 0, 0
		for _, o in ipairs(try(C_QuestLog.GetQuestObjectives, id) or {}) do
			if usable(o.text) then
				total = total + 1
				if o.finished then done = done + 1 else left[#left + 1] = plain(o.text) end
			end
		end
		if try(C_QuestLog.ReadyForTurnIn, id) == true or (total > 0 and done == total) then
			local who = known and whoIs(field("Quest", id, "finishedBy"))
			return "READY TO TURN IN. " .. (who and "Go to " .. who .. "." or "Every part is done."), "in my log, ready to turn in"
		end
		return "IN YOUR LOG. " .. (#left > 0 and "Left: " .. table.concat(left, ", ") or "You haven't finished it yet."),
			"in my log" .. (total > 0 and string.format(", %d of %d parts done", done, total) or "")
	end
	if not known then
		if isDone(id) then return "ALREADY DONE. You have completed this quest.", "already completed" end
		return "UNKNOWN. " .. (questDB and "Questie's database doesn't have this quest."
			or "Questie's database isn't loaded, so I can't tell if you can do it."), "not in my log"
	end
	local state = questState(id, log)
	if state == "done" then return "ALREADY DONE. You have completed this quest.", "already completed" end
	if state == "closed" then return "NO LONGER AVAILABLE. You did another quest that replaces it.", "no longer available to me" end
	if state == "other" then return "NOT FOR YOU. It's for another race or class.", "not for my race or class" end
	local who = whoIs(field("Quest", id, "startedBy"))
	local starts = who and "Starts with " .. who .. "." or ""
	local need, level = field("Quest", id, "requiredLevel"), try(UnitLevel, "player")
	if type(need) == "number" and type(level) == "number" and need > level then
		return "NEEDS LEVEL " .. need .. ". " .. starts, "not started, needs level " .. need
	end
	local before = questBefore(id)
	if before then
		local name = questName(before) or ("quest " .. before)
		if name == questName(id) then name = "the earlier part, also called " .. name end
		return "NOT YET. First finish " .. name .. ".", "not started, first needs " .. name
	end
	return "YOU CAN PICK THIS UP. Not in your log yet. " .. starts, "not started, can be picked up"
end

-- Rewards, from your quest log or from the quest giver's window.
local function questRewards(id, logged, parts)
	local lists, money, answered = {}, nil, false
	local function read(kind, count, info, link)
		local list = {kind = kind}
		answered = answered or type(count) == "number"
		for i = 1, math.min(type(count) == "number" and count or 0, 6) do
			local name, _, amount, _, _, itemID = try(info, i)
			local full = try(link, i)
			itemID = idOf(full) or (type(itemID) == "number" and itemID) or nil
			if itemID then
				list[#list + 1] = {id = itemID, link = usable(full) and full or ("item:" .. itemID), amount = amount,
					name = usable(name) and plain(name) or ("item " .. itemID)}
			end
		end
		if #list > 0 then lists[#lists + 1] = list end
	end
	if logged then
		-- The game only answers for the selected quest, so select it for a moment.
		local before = try(C_QuestLog.GetSelectedQuest)
		try(C_QuestLog.SetSelectedQuest, id)
		read("Choose one of these rewards", try(GetNumQuestLogChoices, id, true), function(i) return GetQuestLogChoiceInfo(i, id) end,
			function(i) return GetQuestLogItemLink("choice", i) end)
		read("You always get", try(GetNumQuestLogRewards, id), function(i) return GetQuestLogRewardInfo(i, id) end,
			function(i) return GetQuestLogItemLink("reward", i) end)
		money = try(GetQuestLogRewardMoney, id)
		if type(before) == "number" and before > 0 then try(C_QuestLog.SetSelectedQuest, before) end
	elseif QuestFrame and QuestFrame:IsShown() and try(GetQuestID) == id then
		read("Choose one of these rewards", try(GetNumQuestChoices), function(i) return GetQuestItemInfo("choice", i) end,
			function(i) return GetQuestItemLink("choice", i) end)
		read("You always get", try(GetNumQuestRewards), function(i) return GetQuestItemInfo("reward", i) end,
			function(i) return GetQuestItemLink("reward", i) end)
		money = try(GetRewardMoney)
	else
		return
	end
	local covered = {}
	for _, list in ipairs(lists) do
		parts[#parts + 1] = "\n" .. list.kind .. ":"
		for _, item in ipairs(list) do
			local slots = slotsFor(item.link)
			if slots then
				parts[#parts + 1] = "\nReward item (ID " .. item.id .. "):\n" .. tooltipText(item.link)
				compareGear(item.id, slots, parts, covered)
			else
				parts[#parts + 1] = "- " .. item.name .. ((tonumber(item.amount) or 1) > 1 and " x" .. item.amount or "")
			end
		end
	end
	if type(money) == "number" and money > 0 then
		parts[#parts + 1] = string.format("\nMoney reward: %dg %ds", math.floor(money / 10000), math.floor(money / 100) % 100)
	elseif #lists == 0 and answered then
		parts[#parts + 1] = "\nRewards: no items or money"
	end
end

local function describeQuest(link, parts)
	local id = tonumber(link:match("quest:(%d+)"))
	if not id then parts[#parts + 1] = "\nLinked quest:\n" .. tooltipText(link) return end
	local log = readQuestLog()
	local verdict, status = questStatus(id, log)
	quickCheck = quickCheck or verdict
	local about = {"\nLinked quest (ID " .. id .. "):", log[id] or questName(id) or "Unknown name"}
	local function add(text) about[#about + 1] = text end
	if questDB then
		local level, need = field("Quest", id, "questLevel"), field("Quest", id, "requiredLevel")
		if type(level) == "number" and level > 0 then
			add("Level " .. level .. " quest" .. (type(need) == "number" and need > 0 and ", from level " .. need or ""))
		end
	end
	add("My status: " .. status)
	for _, o in ipairs(log[id] and try(C_QuestLog.GetQuestObjectives, id) or {}) do
		if usable(o.text) then add("Objective: " .. plain(o.text) .. (o.finished and " (done)" or "")) end
	end
	local index = log[id] and try(C_QuestLog.GetLogIndexForQuestID, id)
	local story, goal = nil, nil
	if index then story, goal = try(GetQuestLogQuestText, index) end
	if usable(goal) then
		add("Goal: " .. trim(plain(goal)):gsub("%s*\n%s*", " "))
	elseif questDB then
		eachOf(field("Quest", id, "objectivesText"), function(text)
			if usable(text) then add("Goal: " .. trim(plain(text)):gsub("%s*\n%s*", " ")) end
		end)
	end
	if usable(story) then add("Quest text: " .. trim(plain(story)):gsub("%s*\n%s*", " "):sub(1, 900)) end
	if questDB then
		local from, to = whoIs(field("Quest", id, "startedBy")), whoIs(field("Quest", id, "finishedBy"))
		if from then add("Starts with: " .. from) end
		if to then add("Turn in to: " .. to) end
		local chain = questChain(id, log)
		if chain then add(chain) end
	end
	parts[#parts + 1] = table.concat(about, "\n")
	-- With "Send bags and banks" on: where you have what it asks for.
	if SagestoneDB.storage and questDB then
		local objectives, count = field("Quest", id, "objectives"), 0
		eachOf(type(objectives) == "table" and objectives[3], function(o)
			local place = count < 8 and type(o) == "table" and type(o[1]) == "number" and whereIs(o[1])
			if place then
				count = count + 1
				parts[#parts + 1] = place
			end
		end)
	end
	questRewards(id, log[id] ~= nil, parts)
end

local function character()
	local parts = {}
	local race, class = try(UnitRace, "player"), try(UnitClass, "player")
	parts[#parts + 1] = string.format("\nCharacter: level %s %s %s", tostring(try(UnitLevel, "player") or "?"), plain(race), plain(class))
	local zone = try(GetRealZoneText)
	if usable(zone) then parts[#parts + 1] = "Zone: " .. plain(zone) end
	if GetProfessions and GetProfessionInfo then
		local names = {}
		local a, b = try(GetProfessions)
		for _, index in pairs({a, b}) do
			local name, _, rank = try(GetProfessionInfo, index)
			if usable(name) then names[#names + 1] = plain(name) .. " " .. tostring(rank or "") end
		end
		if #names > 0 then parts[#parts + 1] = "Professions: " .. table.concat(names, ", ") end
	end
	local gear = {}
	for slot = 1, 18 do
		local link = slot ~= 4 and try(GetInventoryItemLink, "player", slot)
		if usable(link) then gear[#gear + 1] = plain(link) end
	end
	if #gear > 0 then parts[#parts + 1] = "Equipped gear: " .. table.concat(gear, ", ") end
	for _, set in ipairs(comparedSets()) do
		local names = {}
		for slot = 1, 18 do
			local id = set.items[slot]
			local name = id and try(C_Item and C_Item.GetItemNameByID, id)
			if usable(name) then names[#names + 1] = plain(name) end
		end
		parts[#parts + 1] = "Equipment set \"" .. set.name .. "\": " .. table.concat(names, ", ")
	end
	return table.concat(parts, "\n")
end

-- The app looks for the first line of this, to send only the newest copy to Claude.
local function storage()
	local out = {"\nWhat I have stored (banks as of each character's last visit):"}
	local list, problem = characters()
	for _, who in ipairs(list or {}) do
		out[#out + 1] = "Bags of " .. who.name .. ": " .. countItems(who.bags)
		if who.bank then out[#out + 1] = "Bank of " .. who.name .. ": " .. countItems(who.bank) end
	end
	if problem then out[#out + 1] = "Bags and banks: " .. problem end
	return table.concat(out, "\n")
end

-- Full lists go only with typed questions. Asking about an item needs just the line above.
local function buildBody(question, typed)
	local parts = {"Question: " .. trim(plain(question))}
	local seen, count = {}, 0
	for link in question:gmatch("|H.-|h.-|h") do
		local kind, id = link:match("|H(%a+):(%d+)")
		local key = (kind or "?") .. ":" .. (id or "?")
		if kind and not seen[key] and count < MAX_LINKS then
			seen[key], count = true, count + 1
			local target = link:match("|H(.-)|h")
			if kind == "item" then
				describeItem(target, parts)
				local place = SagestoneDB.storage and idOf(target) and whereIs(idOf(target))
				if place then parts[#parts + 1] = place end
			elseif kind == "quest" then
				describeQuest(target, parts)
			else
				parts[#parts + 1] = "\nLinked " .. kind .. " (ID " .. id .. "):\n" .. tooltipText(target)
			end
		end
	end
	parts[#parts + 1] = character()
	if SagestoneDB.storage and typed then parts[#parts + 1] = storage() end
	return table.concat(parts, "\n")
end

---------------------------------------------------------------------------
-- Crafting: what a recipe needs, what you have, and what is left to buy
---------------------------------------------------------------------------
-- Common materials that profession vendors sell without limit, so the auction house is rarely worth it.
local VENDOR = {}
for _, id in ipairs({
	3371, 3372, 8925, 18256, -- vials
	2320, 2321, 4291, 8343, 14341, -- threads
	2324, 2325, 2604, 2605, 4340, 4341, 4342, 6260, 6261, 10290, -- bleach and dyes
	2880, 3466, 3857, -- fluxes and coal
	2678, 2692, 3713, 159, -- spices and water
	4289, 4399, 4400, 4470, 6217, 10647, 10648, -- salt, stocks, wood, rod, ink, parchment
}) do VENDOR[id] = true end

-- {name, icon, output = item ID, least, most = made each time, materials = {{id, need}}}, or nil
local function readRecipe(id)
	local schematic = C_TradeSkillUI and try(C_TradeSkillUI.GetRecipeSchematic, id, false)
	if type(schematic) ~= "table" or type(schematic.reagentSlotSchematics) ~= "table" then return nil end
	local basic = Enum and Enum.CraftingReagentType and Enum.CraftingReagentType.Basic or 1
	local materials, byID = {}, {}
	for _, slot in ipairs(schematic.reagentSlotSchematics) do
		local first = (slot.required or slot.reagentType == basic) and type(slot.reagents) == "table" and slot.reagents[1]
		local item, need = first and first.itemID, slot.quantityRequired
		if item and type(need) == "number" and need > 0 then
			if byID[item] then
				byID[item].need = byID[item].need + need
			else
				byID[item] = {id = item, need = need}
				materials[#materials + 1] = byID[item]
			end
		end
	end
	if #materials == 0 then return nil end
	local least = math.max(1, schematic.quantityMin or 1)
	return {name = usable(schematic.name) and plain(schematic.name) or "Recipe", icon = schematic.icon, output = schematic.outputItemID,
		least = least, most = math.max(least, schematic.quantityMax or 1), materials = materials, asked = {}}
end

-- What the missing materials cost, next to buying the finished thing.
local function craftCost(recipe, amount, plan)
	local cost, known, unknown, vendors, oldest, from = 0, 0, 0, false, nil, nil
	local function use(id)
		local price, days, source = priceOf(id)
		if price then
			from = from or source
			oldest = days and math.max(days, oldest or 0) or oldest
		end
		return price
	end
	for _, row in ipairs(plan) do
		if row.buy > 0 then
			if VENDOR[row.id] then
				vendors = true
			else
				local price = use(row.id)
				if price then cost, known, row.cost = cost + price * row.buy, known + 1, price * row.buy else unknown = unknown + 1 end
			end
		end
	end
	local words = {}
	if known > 0 then
		words[1] = "Missing materials: about " .. money(cost) .. (vendors and ", plus what vendors sell" or "")
			.. (unknown > 0 and ", without " .. unknown .. " that " .. (unknown == 1 and "has" or "have") .. " no known price" or "") .. "."
	end
	local each = recipe.output and use(recipe.output)
	if each then
		local whole = each * amount
		words[#words + 1] = "Buying " .. (amount == 1 and "it" or "all " .. amount) .. " finished: about " .. money(whole) .. "."
		if known > 0 and unknown == 0 and math.abs(whole - cost) > whole * 0.05 then
			words[#words + 1] = cost < whole and "Crafting is cheaper." or "Buying is cheaper."
		end
	end
	if #words == 0 then return nil end
	return table.concat(words, " "), "Prices from " .. from .. (oldest and ", the oldest " .. priceAge(oldest) or "") .. "."
end

-- For making this many: how often to craft, and per material what to use from bags and bank and what to buy.
local function planCraft(recipe, amount)
	local crafts, plan, toBuy = math.ceil(amount / recipe.least), {}, 0
	for _, material in ipairs(recipe.materials) do
		local bags = try(C_Item.GetItemCount, material.id) or 0
		local all = math.max(bags, try(C_Item.GetItemCount, material.id, true, false, true, true) or 0)
		local need = material.need * crafts
		local use = math.min(need, all)
		local row = {id = material.id, need = need, use = use, buy = need - use, fromBank = math.max(0, use - bags)}
		if row.buy > 0 then toBuy = toBuy + 1 end
		plan[#plan + 1] = row
	end
	return crafts, plan, toBuy
end

---------------------------------------------------------------------------
-- The small box: type a question, or press Ctrl+C to send one.
-- The conversation itself is in the app's window, over the game.
---------------------------------------------------------------------------
local TYPE_WIDTH, TYPE_HEIGHT, COPY_WIDTH, CRAFT_WIDTH = 500, 152, 380, 440
local GOLD, WHITE, SOFT = {1, 0.82, 0}, {1, 1, 1}, {0.75, 0.72, 0.65}
local GREEN, YELLOW = {0.25, 1, 0.25}, {1, 0.9, 0.3}
local BOOK = "Interface\\Icons\\INV_Misc_Book_09"
local NOTE = "Interface\\Icons\\INV_Misc_Note_01"
local ASK_HINT = "Type a question. Shift+click or Ctrl+click an item or quest to link it."

local frame, typing, box, scroll, hint -- the box and its typing side
local copying, copyBox, itemIcon, itemEdge, itemName, asked, checkCard, checkHead, checkText, press, bigText
local crafting, craftIcon, craftEdge, craftName, craftCount, craftSummary, craftFoot -- the crafting side
local craftRows = {}
local CRAFT_FOOT = "Press Enter to walk around with this open. At the auction house, Shift+click a material to put it in the search box."
local recipe -- what readRecipe returned for the recipe on show
local payload = ""
local fromTyping = false -- whether Esc goes back to a typed question
local lastLink, lastLinkTime

local function complain(text) UIErrorsFrame:AddMessage(text, 1, 0.1, 0.1) end

local function paint(text, color) text:SetTextColor(color[1], color[2], color[3]) end

local function itemLook(link)
	local id = idOf(link)
	local icon = id and try(C_Item and C_Item.GetItemIconByID, id)
	local quality = try(C_Item and C_Item.GetItemQualityByID, link)
	local color = quality and ITEM_QUALITY_COLORS and ITEM_QUALITY_COLORS[quality]
	return icon or BOOK, color and {color.r, color.g, color.b} or WHITE
end

-- Icon, colour, name and short wording for the top of the box.
local function headline(question)
	local link = question:match("|H(item:.-)|h")
	if not link then
		local kind, name = question:match("|H(%a+):.-|h%[?(.-)%]?|h")
		if not kind then return BOOK, GOLD, "Your question", trim(plain(question)) end
		local words = trim(plain(trim((question:gsub("|c[^|]*|H.-|h.-|h|r", "", 1)))))
		if words == MY_QUEST_QUESTION then words = "What do I do next, and which reward?"
		elseif words == LINKED_QUEST_QUESTION then words = "What is this quest, and is it worth doing?" end
		return kind == "quest" and NOTE or BOOK, GOLD, plain(name), words
	end
	local icon, color = itemLook(link)
	local name = question:match("|Hitem:.-|h%[?(.-)%]?|h") or "?"
	-- The item is named above, so leave it out of the wording.
	local words = trim(plain(trim((question:gsub("|c[^|]*|Hitem:.-|h.-|h|r", "", 1)))))
	if words:find(GEAR_QUESTION, 1, true) then words = "Is this an upgrade for my sets?"
	elseif words:find(WORN_QUESTION, 1, true) then words = "Is this an upgrade?"
	elseif words:find(HOVER_QUESTION, 1, true) then words = "What is this for, and can I get rid of it?"
	elseif words:find(LINKED_ITEM_QUESTION, 1, true) then words = "What is this, and is it worth getting?" end
	return icon, color, name, words
end

local function checkColor(verdict)
	for _, start in ipairs({"KEEP", "USEFUL", "IN YOUR LOG", "NOT YET", "NEEDS LEVEL"}) do
		if verdict:find("^" .. start) then return YELLOW end
	end
	for _, start in ipairs({"PROBABLY SAFE", "YOU CAN", "READY"}) do
		if verdict:find("^" .. start) then return GREEN end
	end
	return WHITE
end

local function refreshHint()
	hint:SetShown(box:GetText() == "")
	if typing.send then typing.send:SetEnabled(trim(plain(box:GetText())) ~= "") end
end

local function showTyping()
	copying:Hide()
	crafting:Hide()
	typing:Show()
	frame:SetSize(TYPE_WIDTH, TYPE_HEIGHT)
	frame:Show()
	refreshHint()
	-- Wait a frame so the key itself isn't typed into the box.
	C_Timer.After(0, function() if typing:IsShown() then box:SetFocus() end end)
end

local function selectPayload()
	copyBox:SetText(payload)
	copyBox:SetFocus()
	copyBox:SetCursorPosition(0)
	copyBox:HighlightText()
end

local function showCopy(question, verdict, typed)
	fromTyping = typed
	local icon, color, name, words = headline(question)
	itemIcon:SetTexture(icon)
	itemEdge:SetVertexColor(color[1], color[2], color[3])
	itemName:SetText(name)
	paint(itemName, color)
	asked:SetText(words)
	local y = 16 + math.max(40, itemName:GetStringHeight() + 3 + asked:GetStringHeight()) + 12

	checkCard:SetShown(verdict ~= nil)
	if verdict then
		local head, rest = verdict:match("^([%u%d%s]+)%.%s*(.*)$")
		head = head and head:sub(1, 1) .. head:sub(2):lower() or "Quick check"
		checkHead:SetText(head)
		paint(checkHead, checkColor(verdict))
		checkText:SetText(rest or verdict)
		local height = 10 + checkHead:GetStringHeight() + 3 + checkText:GetStringHeight() + 10
		checkCard:SetHeight(height)
		checkCard:SetPoint("TOPLEFT", 16, -y)
		y = y + height + 10
	end
	press:SetPoint("TOPLEFT", 16, -y)
	frame:SetSize(COPY_WIDTH, y + 60 + 16)

	typing:Hide()
	crafting:Hide()
	copying:Show()
	frame:Show()
	selectPayload()
end

local newCraftRow -- set below

local function refreshCraft()
	if not (recipe and crafting:IsVisible()) then return end
	local amount = craftCount:GetNumber()
	local crafts, plan, toBuy = planCraft(recipe, amount)
	if amount < 1 then
		craftSummary:SetText("Type how many you want to make.")
		paint(craftSummary, SOFT)
	else
		local text = toBuy == 0 and "You have everything." or "Buy " .. toBuy .. (toBuy == 1 and " material." or " different materials.")
		if recipe.most > 1 then
			local each = recipe.least == recipe.most and recipe.least or recipe.least .. " to " .. recipe.most
			text = text .. " Each craft makes " .. each .. ", so craft " .. crafts .. (crafts == 1 and " time." or " times.")
		end
		local cost, source = craftCost(recipe, amount, plan)
		craftSummary:SetText(text .. (cost and "\n" .. cost or ""))
		paint(craftSummary, toBuy == 0 and GREEN or YELLOW)
		craftFoot:SetText((source and source .. " " or "") .. CRAFT_FOOT)
	end

	local y = 68 + craftSummary:GetStringHeight() + 34
	for i, item in ipairs(plan) do
		local row = craftRows[i] or newCraftRow()
		craftRows[i] = row
		local name, link = try(C_Item.GetItemInfo, item.id)
		if not usable(name) and not recipe.asked[item.id] then
			recipe.asked[item.id] = true -- once, or a failed answer would start it again
			try(C_Item.RequestLoadItemDataByID, item.id)
		end
		local icon, color = itemLook("item:" .. item.id)
		row.link = usable(link) and link or nil
		row.item = item.id
		row.icon:SetTexture(icon)
		row.name:SetText(usable(name) and plain(name) or "Loading...")
		paint(row.name, color)
		row.need:SetText(item.need)
		row.use:SetText(item.use)
		row.buy:SetText(item.buy)
		paint(row.buy, item.buy > 0 and YELLOW or GREEN)

		local notes = {}
		if item.fromBank > 0 then notes[1] = item.fromBank .. " from your bank" end
		if item.cost then notes[#notes + 1] = "about " .. money(item.cost) .. " to buy" end
		if item.buy > 0 then
			local ok, bind = pcall(function() return (select(14, C_Item.GetItemInfo(item.id))) end)
			if VENDOR[item.id] then
				notes[#notes + 1] = "vendors sell it"
			elseif ok and (bind == 1 or bind == 4) then -- binds when picked up, or a quest item
				notes[#notes + 1] = "soulbound, can't be bought"
			end
		end
		local note = table.concat(notes, "; ")
		row.note:SetText(note:sub(1, 1):upper() .. note:sub(2))
		row.name:ClearAllPoints()
		row.name:SetPoint("LEFT", row.icon, "RIGHT", 8, note ~= "" and 7 or 0)
		row:ClearAllPoints()
		row:SetPoint("TOPLEFT", 16, -y)
		row:Show()
		y = y + row:GetHeight()
	end
	for i = #plan + 1, #craftRows do craftRows[i]:Hide() end
	craftFoot:ClearAllPoints()
	craftFoot:SetPoint("TOPLEFT", 18, -y - 8)
	frame:SetSize(CRAFT_WIDTH, y + 8 + craftFoot:GetStringHeight() + 16)
end

-- The game can give 0 for a recipe's own icon, which draws nothing.
local function usableIcon(icon) return icon ~= 0 and icon or nil end

local function showCraft(found)
	recipe = found
	local icon, color = nil, GOLD
	if recipe.output then icon, color = itemLook("item:" .. recipe.output) end
	craftIcon:SetTexture(icon ~= BOOK and usableIcon(icon) or usableIcon(recipe.icon) or BOOK)
	craftEdge:SetVertexColor(color[1], color[2], color[3])
	craftName:SetText(recipe.name)
	paint(craftName, color)
	payload = ""
	typing:Hide()
	copying:Hide()
	crafting:Show()
	frame:Show()
	craftCount:SetText("1")
	refreshCraft()
	-- Wait a frame so the key itself isn't typed into the box.
	C_Timer.After(0, function()
		if not crafting:IsVisible() then return end
		craftCount:SetFocus()
		craftCount:HighlightText()
	end)
end

local function ask(question, typed)
	if InCombatLockdown() then complain("Sagestone can't be used in combat.") return end
	quickCheck = nil
	payload = wrap(newID(), buildBody(question, typed))
	hovered, fromChat = nil, false
	showCopy(question, quickCheck, typed)
end

local function send()
	local question = box:GetText()
	if trim(plain(question)) ~= "" then
		ask(question, true)
	else
		complain("Type a question first.")
	end
end

local function cancelCopy()
	payload = ""
	copyBox:SetText("")
	if fromTyping then showTyping() else frame:Hide() end
end

local function copied()
	payload = ""
	copyBox:SetText("")
	if fromTyping then box:SetText("") end
	frame:Hide()
end

local function insertLink(link)
	if not (box and frame:IsShown() and typing:IsShown() and box:HasFocus() and usable(link)) then return end
	if link == lastLink and GetTime() == lastLinkTime then return end
	lastLink, lastLinkTime = link, GetTime()
	box:Insert(link .. " ")
	refreshHint()
	-- The normal click can also open these; close them since we used the click.
	C_Timer.After(0, function()
		if StackSplitFrame and StackSplitFrame:IsShown() then StackSplitFrame:Hide() end
		if IsControlKeyDown() and DressUpFrame and DressUpFrame:IsShown() and not InCombatLockdown() then
			HideUIPanel(DressUpFrame)
		end
	end)
end

---------------------------------------------------------------------------
-- Building the box, from the game's own templates
---------------------------------------------------------------------------
local function newText(parent, font, color, width)
	local text = parent:CreateFontString(nil, "OVERLAY", font)
	text:SetJustifyH("LEFT")
	if width then text:SetWidth(width) end
	if color then paint(text, color) end
	return text
end

-- An edit box inside a scroll frame, so long text can't spill out.
local function newEditBox(parent, width)
	local area = CreateFrame("ScrollFrame", nil, parent)
	area:SetPoint("TOPLEFT", 10, -9)
	area:SetPoint("BOTTOMRIGHT", -10, 9)
	local edit = CreateFrame("EditBox", nil, area)
	edit:SetMultiLine(true)
	edit:SetAutoFocus(false)
	edit:SetFontObject(ChatFontNormal)
	edit:SetWidth(width)
	edit:SetMaxBytes(0)
	edit:SetMaxLetters(0)
	area:SetScrollChild(edit)
	return edit, area
end

local watchLinks -- set below

local function buildTyping()
	typing = CreateFrame("Frame", nil, frame)
	typing:SetAllPoints()
	local title = newText(typing, "GameFontNormalMed2", GOLD)
	title:SetPoint("TOPLEFT", 18, -14)
	title:SetText("Sagestone")

	local holder = CreateFrame("Frame", nil, typing, "InsetFrameTemplate")
	holder:SetPoint("TOPLEFT", 16, -36)
	holder:SetPoint("TOPRIGHT", -16, -36)
	holder:SetHeight(66)
	holder:EnableMouse(true)
	box, scroll = newEditBox(holder, TYPE_WIDTH - 52)
	holder:SetScript("OnMouseDown", function() box:SetFocus() end)
	hint = holder:CreateFontString(nil, "OVERLAY", "GameFontDisable")
	hint:SetPoint("TOPLEFT", 12, -11)
	hint:SetPoint("TOPRIGHT", -12, -11)
	hint:SetJustifyH("LEFT")
	hint:SetText(ASK_HINT)

	box:SetScript("OnCursorChanged", function(_, _, y, _, height)
		local top, seen = scroll:GetVerticalScroll(), scroll:GetHeight()
		if -y < top then
			scroll:SetVerticalScroll(math.max(0, -y))
		elseif -y + height > top + seen then
			scroll:SetVerticalScroll(-y + height - seen)
		end
	end)
	box:SetScript("OnEnterPressed", function(self)
		if IsShiftKeyDown() then self:Insert("\n") else send() end
	end)
	box:SetScript("OnEscapePressed", function() frame:Hide() end)
	box:SetScript("OnTextChanged", refreshHint)

	local check = CreateFrame("CheckButton", nil, typing, "UICheckButtonTemplate")
	check:SetSize(24, 24)
	check:SetPoint("BOTTOMLEFT", 14, 13)
	check:SetChecked(SagestoneDB.storage and true or false)
	check:SetScript("OnClick", function(self)
		SagestoneDB.storage = self:GetChecked() and true or false
		PlaySound(SOUNDKIT.IG_MAINMENU_OPTION_CHECKBOX_ON)
	end)
	local label = newText(typing, "GameFontNormalSmall")
	label:SetPoint("LEFT", check, "RIGHT", 2, 0)
	label:SetText("Send bags and banks (with alts)")

	local button = CreateFrame("Button", nil, typing, "UIPanelButtonTemplate")
	button:SetSize(90, 24)
	button:SetPoint("BOTTOMRIGHT", -16, 14)
	button:SetText("Send")
	button:SetScript("OnClick", send)
	typing.send = button
	refreshHint()

	local menu = CreateFrame("DropdownButton", nil, typing, "WowStyle1DropdownTemplate")
	menu:SetWidth(110)
	menu:SetPoint("RIGHT", button, "LEFT", -8, 0)
	menu:SetSelectionText(function() return "Options" end)
	menu:SetupMenu(function(_, root)
		local sets = equipmentSets()
		if #sets > 0 then root:CreateTitle("Compare gear with") end
		for _, set in ipairs(sets) do
			root:CreateCheckbox(set.name, function() return isCompared(set) end, function()
				local compared = isCompared(set)
				SagestoneDB.sets = SagestoneDB.sets or {}
				SagestoneDB.sets[set.name] = not compared
			end)
		end
		if #sets > 0 then root:CreateDivider() end
		addBagChoices(root)
		root:CreateDivider()
		addPriceChoices(root)
		root:CreateDivider()
		root:CreateTitle("When hovering")
		root:CreateCheckbox("Show tooltips for chat links", function() return not SagestoneDB.noTips end,
			function() SagestoneDB.noTips = not SagestoneDB.noTips or nil end)
		root:CreateCheckbox("Show the Sagestone key", function() return not SagestoneDB.noHint end,
			function() SagestoneDB.noHint = not SagestoneDB.noHint or nil end)
	end)
end

local function buildCopying()
	copying = CreateFrame("Frame", nil, frame)
	copying:SetAllPoints()
	copying:Hide()
	itemIcon = copying:CreateTexture(nil, "ARTWORK")
	itemIcon:SetPoint("TOPLEFT", 18, -16)
	itemIcon:SetSize(38, 38)
	itemIcon:SetTexCoord(0.07, 0.93, 0.07, 0.93)
	itemEdge = copying:CreateTexture(nil, "OVERLAY")
	itemEdge:SetPoint("TOPLEFT", itemIcon, -1, 1)
	itemEdge:SetPoint("BOTTOMRIGHT", itemIcon, 1, -1)
	itemEdge:SetTexture("Interface\\Common\\WhiteIconFrame")
	local width = COPY_WIDTH - 68 - 16
	itemName = newText(copying, "GameFontNormalMed2", WHITE, width)
	itemName:SetPoint("TOPLEFT", 68, -17)
	asked = newText(copying, "GameFontHighlight", SOFT, width)
	asked:SetPoint("TOPLEFT", itemName, "BOTTOMLEFT", 0, -3)
	asked:SetMaxLines(3)

	checkCard = CreateFrame("Frame", nil, copying, "TooltipBackdropTemplate")
	checkCard:SetWidth(COPY_WIDTH - 32)
	checkHead = newText(checkCard, "GameFontNormalMed2", WHITE, COPY_WIDTH - 56)
	checkHead:SetPoint("TOPLEFT", 12, -10)
	checkText = newText(checkCard, "ChatFontNormal", WHITE, COPY_WIDTH - 56)
	checkText:SetPoint("TOPLEFT", checkHead, "BOTTOMLEFT", 0, -3)

	press = CreateFrame("Frame", nil, copying, "InsetFrameTemplate")
	press:SetSize(COPY_WIDTH - 32, 60)
	press:EnableMouse(true)
	press:SetScript("OnMouseDown", selectPayload)
	bigText = press:CreateFontString(nil, "OVERLAY", "GameFontNormalLarge")
	bigText:SetPoint("CENTER", 0, 8)
	local small = press:CreateFontString(nil, "OVERLAY", "GameFontHighlightSmall")
	small:SetPoint("TOP", bigText, "BOTTOM", 0, -5)
	small:SetText("Esc to cancel")

	-- The block still copies, but nobody needs to see it: one pixel shows, in a clear colour.
	local area
	copyBox, area = newEditBox(press, COPY_WIDTH - 52)
	area:ClearAllPoints()
	area:SetPoint("BOTTOMRIGHT", -6, 6)
	area:SetSize(1, 1)
	copyBox:SetAlpha(0)
	copyBox:SetTextColor(0, 0, 0, 0)
	copyBox:SetHighlightColor(0, 0, 0, 0)
	copyBox:EnableMouse(false)
	copyBox:SetScript("OnEditFocusGained", function() bigText:SetText("Press Ctrl+C to ask") end)
	copyBox:SetScript("OnEditFocusLost", function() bigText:SetText("Click here, then press Ctrl+C") end)
	copyBox:SetScript("OnEscapePressed", cancelCopy)
	copyBox:SetScript("OnTextChanged", function(_, userInput)
		if userInput and payload ~= "" then selectPayload() end -- keep the block intact
	end)
	copyBox:SetScript("OnKeyDown", function(_, key)
		if key ~= "C" or not IsControlKeyDown() or payload == "" then return end
		local sent = payload
		C_Timer.After(0.2, function() -- let the game finish copying first
			if payload == sent then copied() end
		end)
	end)
end

function newCraftRow()
	local row = CreateFrame("Button", nil, crafting)
	row:SetSize(CRAFT_WIDTH - 32, 34)
	row:SetHighlightTexture("Interface\\QuestFrame\\UI-QuestTitleHighlight", "ADD")
	row.icon = row:CreateTexture(nil, "ARTWORK")
	row.icon:SetPoint("LEFT", 2, 0)
	row.icon:SetSize(26, 26)
	row.icon:SetTexCoord(0.07, 0.93, 0.07, 0.93)
	row.name = newText(row, "GameFontHighlight", WHITE, CRAFT_WIDTH - 32 - 36 - 190)
	row.name:SetMaxLines(1)
	row.note = newText(row, "GameFontHighlightSmall", SOFT, CRAFT_WIDTH - 32 - 36 - 190)
	row.note:SetMaxLines(1)
	row.note:SetPoint("LEFT", row.icon, "RIGHT", 8, -8)
	for key, right in pairs({need = 132, use = 68, buy = 4}) do
		row[key] = newText(row, "GameFontHighlight", WHITE, 60)
		row[key]:SetJustifyH("RIGHT")
		row[key]:SetPoint("RIGHT", -right, 0)
	end
	row:SetScript("OnEnter", function(self)
		GameTooltip:SetOwner(self, "ANCHOR_RIGHT")
		if pcall(GameTooltip.SetHyperlink, GameTooltip, "item:" .. self.item) then GameTooltip:Show() end
	end)
	row:SetScript("OnLeave", function() GameTooltip:Hide() end)
	-- With the auction house open, the game puts a Shift+clicked item in its search box.
	row:SetScript("OnClick", function(self)
		if self.link and HandleModifiedItemClick then HandleModifiedItemClick(self.link) end
	end)
	return row
end

local function buildCrafting()
	crafting = CreateFrame("Frame", nil, frame)
	crafting:SetAllPoints()
	crafting:Hide()
	craftIcon = crafting:CreateTexture(nil, "ARTWORK")
	craftIcon:SetPoint("TOPLEFT", 18, -16)
	craftIcon:SetSize(38, 38)
	craftIcon:SetTexCoord(0.07, 0.93, 0.07, 0.93)
	craftEdge = crafting:CreateTexture(nil, "OVERLAY")
	craftEdge:SetPoint("TOPLEFT", craftIcon, -1, 1)
	craftEdge:SetPoint("BOTTOMRIGHT", craftIcon, 1, -1)
	craftEdge:SetTexture("Interface\\Common\\WhiteIconFrame")
	craftName = newText(crafting, "GameFontNormalMed2", WHITE, CRAFT_WIDTH - 68 - 90)
	craftName:SetPoint("TOPLEFT", 68, -17)
	craftName:SetMaxLines(1)
	local question = newText(crafting, "GameFontHighlight", SOFT)
	question:SetPoint("TOPLEFT", craftName, "BOTTOMLEFT", 0, -5)
	question:SetText("How many are you making?")

	craftCount = CreateFrame("EditBox", nil, crafting, "InputBoxTemplate")
	craftCount:SetSize(54, 24)
	craftCount:SetPoint("TOPRIGHT", -20, -24)
	craftCount:SetAutoFocus(false)
	craftCount:SetNumeric(true)
	craftCount:SetMaxLetters(4)
	craftCount:SetJustifyH("CENTER")
	craftCount:SetScript("OnTextChanged", refreshCraft)
	craftCount:SetScript("OnEnterPressed", function(self) self:ClearFocus() end)
	craftCount:SetScript("OnEscapePressed", function() frame:Hide() end)

	craftSummary = newText(crafting, "GameFontNormal", WHITE, CRAFT_WIDTH - 36)
	craftSummary:SetPoint("TOPLEFT", 18, -66)
	for key, right in pairs({["Need"] = 132, ["Use yours"] = 68, ["Buy (AH)"] = 4}) do
		local head = newText(crafting, "GameFontNormalSmall", GOLD, 62)
		head:SetJustifyH("RIGHT")
		head:SetPoint("TOPRIGHT", craftSummary, "BOTTOMRIGHT", 2 - right, -14)
		head:SetText(key)
	end
	craftFoot = newText(crafting, "GameFontDisableSmall", nil, CRAFT_WIDTH - 36)
	craftFoot:SetText(CRAFT_FOOT)

	-- Counts follow your bags while the list is open.
	crafting:RegisterEvent("BAG_UPDATE_DELAYED")
	crafting:RegisterEvent("ITEM_DATA_LOAD_RESULT")
	crafting:SetScript("OnEvent", refreshCraft)
end

local function build()
	frame = CreateFrame("Frame", "SagestoneFrame", UIParent)
	frame:Hide()
	CreateFrame("Frame", nil, frame, "DialogBorderDarkTemplate"):SetAllPoints()
	local spot = SagestoneDB.spot
	if spot then
		frame:SetPoint("TOP", UIParent, "BOTTOMLEFT", spot[1], spot[2])
	else
		frame:SetPoint("TOP", 0, -170)
	end
	frame:SetFrameStrata("DIALOG")
	frame:SetToplevel(true)
	frame:SetClampedToScreen(true)
	frame:SetMovable(true)
	frame:EnableMouse(true)
	frame:RegisterForDrag("LeftButton")
	frame:SetScript("OnDragStart", frame.StartMoving)
	frame:SetScript("OnDragStop", function(self)
		self:StopMovingOrSizing()
		-- Remember the top middle, so both sizes of the box open in the same place.
		local x, y = self:GetCenter(), self:GetTop()
		SagestoneDB.spot = {x, y}
		self:ClearAllPoints()
		self:SetPoint("TOP", UIParent, "BOTTOMLEFT", x, y)
	end)
	frame:SetScript("OnShow", function() PlaySound(SOUNDKIT.IG_QUEST_LOG_OPEN) end)
	frame:SetScript("OnHide", function() PlaySound(SOUNDKIT.IG_QUEST_LOG_CLOSE) end)
	tinsert(UISpecialFrames, "SagestoneFrame")
	buildTyping()
	buildCopying()
	buildCrafting()
end

function Sagestone_Open()
	if not frame then build() end
	showTyping()
end

---------------------------------------------------------------------------
-- What the mouse is over: links in chat, items anywhere, quests in the log and tracker
---------------------------------------------------------------------------
local ASKABLE = {item = true, quest = true, spell = true, enchant = true, achievement = true, currency = true}
local chatLink -- {link = ..., frame = ...} while the mouse is over a link in chat
local clickedLink -- the last link you clicked, shown in the game's own pinned tooltip

-- The whole coloured link, from the two pieces the game passes around.
local function fullLink(link, text)
	if not (usable(link) and ASKABLE[link:match("^(%a+):") or ""]) then return nil end
	if not usable(text) then return nil end
	if text:find("|H", 1, true) then text = text:match("|h(.-)|h") or "?" end
	text = plain(text)
	return "|cffffffff|H" .. link .. "|h" .. (text:find("^%[") and text or "[" .. text .. "]") .. "|h|r"
end

local function addKeyHint(tooltip, words)
	if SagestoneDB.noHint then return end
	local key = try(GetBindingKey, "SAGESTONE_HOVER")
	if not usable(key) then return end
	local name = try(GetBindingText, key)
	tooltip:AddLine((usable(name) and name or key) .. ": " .. (words or "Ask Sagestone"), 0.56, 0.85, 0.79)
	tooltip:Show() -- makes room for the line
end

local function overChatLink(_, chat, link, text)
	local full = fullLink(link, text)
	chatLink = full and {link = full, frame = chat} or nil
	if not full or SagestoneDB.noTips then return end
	GameTooltip:SetOwner(chat, "ANCHOR_CURSOR_RIGHT")
	if pcall(GameTooltip.SetHyperlink, GameTooltip, link) then
		GameTooltip:Show()
		addKeyHint(GameTooltip)
	else
		GameTooltip:Hide()
	end
end

local function leftChatLink(_, chat)
	chatLink = nil
	if GameTooltip:GetOwner() == chat then GameTooltip:Hide() end
end

local function mouseIsOver(what)
	return what and what:IsShown() and what:IsMouseOver()
end

local function number(v)
	if issecretvalue and issecretvalue(v) then return nil end
	return type(v) == "number" and v > 0 and v or nil
end

-- Walks up from whatever is under the mouse until something knows its quest.
local function questUnderMouse()
	for _, spot in ipairs(try(GetMouseFoci) or {}) do
		local depth = 0
		while type(spot) == "table" and depth < 12 do
			if try(spot.IsForbidden, spot) then break end
			if spot == QuestFrame then return number(try(GetQuestID)) end
			local id = number(spot.questID) or type(spot.info) == "table" and number(spot.info.questID)
			-- The game's tracker, then Questie's.
			if not id and type(spot.parentModule) == "table" and try(spot.parentModule.MatchesTag, spot.parentModule, "quest") then
				id = number(spot.id)
			end
			id = id or type(spot.Quest) == "table" and number(spot.Quest.Id)
			if id then return id end
			spot, depth = try(spot.GetParent, spot), depth + 1
		end
	end
end

-- The recipe under the mouse in the profession window, and whether the mouse is right on it
-- (its row or its icon) rather than somewhere else on its page.
local function recipeUnderMouse()
	for _, spot in ipairs(try(GetMouseFoci) or {}) do
		local depth, below = 0, nil
		while type(spot) == "table" and depth < 12 do
			if try(spot.IsForbidden, spot) then break end
			local data = try(spot.GetElementData, spot)
			if type(data) == "table" and data.GetData then data = try(data.GetData, data) end
			local info = type(data) == "table" and data.recipeInfo
			local id = type(info) == "table" and number(info.recipeID)
			if id then return id, true end
			id = type(spot.recipeSchematic) == "table" and number(spot.recipeSchematic.recipeID)
			if id then return id, below ~= nil and below == spot.OutputIcon end
			below, spot, depth = spot, try(spot.GetParent, spot), depth + 1
		end
	end
end

local function openCraft(id)
	local found = id and readRecipe(id)
	if not found then return false end
	if InCombatLockdown() then complain("Sagestone can't be used in combat.") return true end
	if not frame then build() end
	showCraft(found)
	return true
end

local function overRecipe(_, row)
	if SagestoneDB.noHint then return end
	-- The game only shows a tooltip here when the name is cut off.
	if not GameTooltip:IsShown() then GameTooltip:SetOwner(row, "ANCHOR_RIGHT") end
	addKeyHint(GameTooltip, "How many to buy?")
end

-- Returns the link, and whether it was posted in chat rather than something of yours.
local function hoveredLink()
	if chatLink and mouseIsOver(chatLink.frame) then return chatLink.link, true end
	if clickedLink and mouseIsOver(ItemRefTooltip) then return clickedLink, true end
	if GameTooltip:IsShown() then
		local _, link = try(TooltipUtil and TooltipUtil.GetDisplayedItem, GameTooltip)
		if not usable(link) then _, link = try(GameTooltip.GetItem, GameTooltip) end
		if usable(link) then return link, false end
	end
	local quest = questUnderMouse()
	if quest then
		return string.format("|cffffff00|Hquest:%d:%d|h[%s]|h|r", quest, number(questDB and field("Quest", quest, "questLevel")) or 0,
			readQuestLog()[quest] or questName(quest) or "Quest " .. quest), false
	end
end

-- One key for everything: it asks about what the mouse is over, and anywhere else you can type.
function Sagestone_AskHovered()
	local link, posted = hoveredLink()
	local recipeID, exact = recipeUnderMouse()
	if (exact or not link) and openCraft(recipeID) then return end
	if not link then Sagestone_Open() return end
	local kind, id = link:match("|H(%a+):(%d+)")
	-- Recipes linked in chat are enchant links, whatever the profession.
	if kind == "enchant" and openCraft(tonumber(id)) then return end
	local lines = {}
	if GameTooltip:IsShown() then
		for i = 2, try(GameTooltip.NumLines, GameTooltip) or 0 do
			local left = _G["GameTooltipTextLeft" .. i]
			local text = left and trim(plain(try(left.GetText, left)))
			if text and text ~= "" and not text:find(": Ask Sagestone$") then lines[#lines + 1] = text end
		end
	end
	local question = OTHER_QUESTION
	if kind == "quest" then
		question = readQuestLog()[tonumber(id)] and MY_QUEST_QUESTION or LINKED_QUEST_QUESTION
	elseif kind == "item" then
		if slotsFor(link) then
			question = #comparedSets() > 0 and GEAR_QUESTION or WORN_QUESTION
		else
			question = posted and LINKED_ITEM_QUESTION or HOVER_QUESTION
		end
	end
	if not frame then build() end
	C_Timer.After(0, function()
		hovered, fromChat = {id = kind == "item" and idOf(link) or nil, lines = lines}, posted
		ask(link .. " " .. question, false)
	end)
end

function watchLinks()
	if EventRegistry then
		EventRegistry:RegisterCallback("ChatFrame.OnHyperlinkEnter", overChatLink, "Sagestone")
		EventRegistry:RegisterCallback("ChatFrame.OnHyperlinkLeave", leftChatLink, "Sagestone")
		EventRegistry:RegisterCallback("QuestMapLogTitleButton.OnEnter", function() addKeyHint(GameTooltip) end, "Sagestone")
		EventRegistry:RegisterCallback("Professions.RecipeListOnEnter", overRecipe, "Sagestone")
	end
	if SetItemRef then
		hooksecurefunc("SetItemRef", function(link, text) clickedLink = fullLink(link, text) or clickedLink end)
	end
end

---------------------------------------------------------------------------
-- Bag cleanup: what to keep, sell, auction or destroy. It only ever shows a list.
---------------------------------------------------------------------------
local startCleanup -- set below

do
local GROUPS = {
	keep = {name = "Keep", color = {0.88, 0.73, 0.23}},
	sell = {name = "Sell to a vendor", color = {0.62, 0.62, 0.62}, frees = true},
	auction = {name = "Try the auction house", color = {0.29, 0.61, 0.88}, frees = true},
	destroy = {name = "Safe to destroy", color = {0.90, 0.33, 0.31}, frees = true},
	ask = {name = "Not sure", color = {0.56, 0.85, 0.79}},
}
local ORDER = {"keep", "sell", "auction", "destroy", "ask"}
local MAX_ASKED = 25

local learnRecipes, sortBags -- set below

do
-- Hearthstone and tools you'd have to buy or make again.
local TOOLS = {}
for _, id in ipairs({
	6948, 2901, 5956, 7005, 6219, 10498, 4471, 9149, 15846, 7148, -- hearthstone, pick, hammer, knife, spanners, flint, stone, shaker, cables
	6218, 6339, 11130, 11145, 16207, 6256, 6365, 6366, 6367, 19022, 19970, -- enchanting rods and fishing poles
}) do TOOLS[id] = true end

-- Which items your recipes use, learned whenever you open a profession window:
-- SagestoneDB.recipes[character] = {name = ..., uses = {[item ID] = profession}, seen = {[profession] = true}}
local function myRecipes()
	local key = myName() .. "-" .. tostring(try(GetRealmName) or "")
	SagestoneDB.recipes = SagestoneDB.recipes or {}
	SagestoneDB.recipes[key] = SagestoneDB.recipes[key] or {name = myName(), uses = {}, seen = {}}
	return SagestoneDB.recipes[key]
end

local learning = 0
function learnRecipes()
	learning = learning + 1
	local mine, turn = myRecipes(), learning
	C_Timer.After(0.5, function() -- the game sends this many times in a row
		if turn ~= learning then return end
		local ui = C_TradeSkillUI
		if not ui or try(ui.IsTradeSkillLinked) or try(ui.IsTradeSkillGuild) or try(ui.IsTradeSkillGuildMember) or try(ui.IsNPCCrafting) then return end
		local about = try(ui.GetBaseProfessionInfo)
		local profession = type(about) == "table" and usable(about.professionName) and plain(about.professionName)
		local ids = try(ui.GetAllRecipeIDs)
		if type(ids) ~= "table" or #ids == 0 then ids = try(ui.GetFilteredRecipeIDs) end
		if not profession or type(ids) ~= "table" or #ids == 0 then return end
		local at = 1
		local function step()
			if turn ~= learning then return end
			local stop = debugprofilestop() + 3
			while ids[at] do
				local info = try(ui.GetRecipeInfo, ids[at])
				local found = type(info) == "table" and info.learned and readRecipe(ids[at])
				for _, material in ipairs(found and found.materials or {}) do mine.uses[material.id] = profession end
				at = at + 1
				if debugprofilestop() > stop then break end
			end
			if ids[at] then C_Timer.After(0, step) else mine.seen[profession] = true end
		end
		step()
	end)
end

-- Your professions: {name = crafts}, where crafts is false for the ones that only gather.
local GATHERING = {[182] = true, [393] = true, [356] = true} -- herbalism, skinning, fishing
local function myProfessions()
	local out = {}
	local indexes = {try(GetProfessions)}
	for i = 1, 6 do
		local result = indexes[i] and {pcall(GetProfessionInfo, indexes[i])}
		if result and result[1] and usable(result[2]) then out[plain(result[2])] = not GATHERING[result[8] or 0] end
	end
	return out
end

local function levelOf(link) return tonumber((try(C_Item.GetDetailedItemLevelInfo, link))) end

-- Gear that isn't in a set, by item level only. Anything close is left for Claude.
local function judgeGear(item, now)
	local level = levelOf(item.link)
	if item.quality >= 4 then return "ask", "Epic, worth a second look" end
	if (item.minLevel or 0) > now.level then return "ask", "You can use it at level " .. item.minLevel end
	if item.loc == "INVTYPE_TRINKET" or item.loc == "INVTYPE_RELIC" or not level then return "ask", "Item level doesn't say enough" end
	local slots, rivals = slotsFor(item.link), {}
	for _, set in ipairs(now.sets) do
		local any = false
		for _, slot in ipairs(slots) do
			local current = set.items[slot]
			if current then
				any = true
				rivals[#rivals + 1] = {name = "your " .. set.name .. " set", level = levelOf((ownedLink(current)))}
			end
		end
		if not any then return "ask", "Your " .. set.name .. " set has nothing there" end
	end
	if #now.sets == 0 then
		for _, slot in ipairs(slots) do
			local worn = try(GetInventoryItemLink, "player", slot)
			if usable(worn) then rivals[#rivals + 1] = {name = "what you're wearing", level = levelOf(worn)} end
		end
		if #rivals == 0 then return "ask", "You wear nothing there" end
	end
	for _, rival in ipairs(rivals) do
		if not rival.level then return "ask", "Can't compare it with " .. rival.name end
		if level + 5 >= rival.level then return "ask", "Might beat " .. rival.name end
	end
	local why = #now.sets > 0 and "Weaker than your sets" or "Weaker than what you're wearing"
	if item.quality >= 2 and not item.bound then return "auction", why end
	if item.quality == 3 then return "ask", "Rare, but weaker than your sets" end
	if not item.worth then return "ask", why .. ", but vendors don't buy it" end
	return "sell", why
end

local function judgeMaterial(item, now)
	local mine = now.recipes.uses[item.id]
	if mine then return "keep", "Your " .. mine .. " uses it" end
	for _, other in pairs(SagestoneDB.recipes) do
		if other ~= now.recipes and other.uses[item.id] then return "keep", plain(other.name) .. "'s " .. other.uses[item.id] .. " uses it" end
	end
	for name, crafts in pairs(now.professions) do
		if crafts and not now.recipes.seen[name] then return "ask", "Open " .. name .. " once so I know what it uses" end
	end
	if item.bound then return "ask", "A material you can't trade" end
	if VENDOR[item.id] and item.worth then return "sell", "None of your recipes use it" end
	return "auction", "None of your recipes use it"
end

-- Where one item goes, and why in a few words.
local function judge(item, now)
	if TOOLS[item.id] then return "keep", "A tool you still need" end
	if now.inSet[item.id] then return "keep", "In your " .. now.inSet[item.id] .. " set" end
	if item.opens then return "keep", "Open it first, there's something inside" end
	if item.starts and not isDone(item.starts) and (not questDB or questState(item.starts, now.objectives.log) == "open") then return "keep", "Starts a quest you haven't done" end
	local _, _, _, word, quest = questCheck(item.id, item.name, item.class, now.objectives)
	if word == "keep" then return "keep", "For " .. quest end
	if item.class == 12 then
		if word == "done" then return item.worth and "sell" or "destroy", "Every quest for it is finished or closed to you" end
		if word == "repeat" then return "ask", "Only a repeatable turn-in uses it" end
		return "ask", now.quests and "A quest item Questie doesn't know" or "Can't check its quest right now"
	end
	if item.class == 13 then return "keep", "A key" end
	if item.quality == 0 then
		if item.worth then return "sell", "Gray, no other use" end
		return "ask", "Gray, but vendors don't buy it"
	end
	if slotsFor(item.link) then return judgeGear(item, now) end
	if item.class == 0 then
		local outgrown = (item.minLevel or 0) > 1 and item.minLevel + 20 <= now.level
		if not outgrown then return "keep", "You can use it" end
		if item.worth then return "sell", "For level " .. item.minLevel .. ", you've outgrown it" end
		return "ask", "For level " .. item.minLevel .. ", but vendors don't buy it"
	end
	if item.class == 7 then return judgeMaterial(item, now) end
	if item.class == 9 then
		local known = tooltipText(item.link):find(ITEM_SPELL_KNOWN or "Already known", 1, true)
		if not known and now.professions[item.subType or ""] ~= nil then return "keep", "You could still learn it" end
		if item.bound then return known and item.worth and "sell" or "ask", known and "You already know it" or "Not for your professions" end
		return "auction", known and "You already know it" or "Not for your professions"
	end
	if item.class == 5 and now.recipes.uses[item.id] then return judgeMaterial(item, now) end
	return "ask", item.class == 1 and "A spare bag" or "I can't tell what it's for"
end

-- What it is worth, which can change where it goes: the auction house keeps 5% and takes effort.
local GAIN = 5000 -- for less than 50 silver in all, a vendor is easier
local function weigh(item)
	if item.group ~= "sell" and (item.group ~= "auction") then return end
	local tradable = item.group == "auction" or not item.bound and item.bind ~= 1 and item.bind ~= 4
	local price, days, from = nil, nil, nil
	if tradable then price, days, from = priceOf(item.id, item.link) end
	local vendor = item.worth and item.vendor or 0
	if price then
		item.price = "Auction house: about " .. money(price) .. " each (" .. from .. (days and ", " .. priceAge(days) or "") .. ")"
		local gain = (price * 0.95 - vendor) * item.count
		if item.group == "auction" and vendor > 0 and (gain < GAIN and price * 0.95 < vendor * 2) then
			item.group, item.why = "sell", "Vendors pay about as much"
		elseif item.group == "sell" and gain >= GAIN and price * 0.95 >= vendor * 2 then
			item.group, item.why = "auction", item.why .. ", but worth more here"
		end
	end
	local each = item.group == "sell" and vendor or price
	item.total = each and each > 0 and each * item.count or nil
end

-- Reads your bags and sorts everything: {keep = {item...}, ...}, slots taken by group, and the group for each slot.
function sortBags()
	local now = {
		level = try(UnitLevel, "player") or 1, sets = comparedSets(), inSet = {}, objectives = readObjectives(),
		professions = myProfessions(), recipes = myRecipes(), quests = questDB ~= nil and indexReady,
	}
	for _, set in ipairs(equipmentSets()) do
		for _, id in pairs(set.items) do now.inSet[id] = now.inSet[id] or set.name end
	end
	local result, free, where = {}, 0, {}
	for _, key in ipairs(ORDER) do result[key] = {} end
	local seen, order = {}, {}
	for bag = 0, LAST_BAG do
		for slot = 1, try(C_Container.GetContainerNumSlots, bag) or 0 do
			local info = try(C_Container.GetContainerItemInfo, bag, slot)
			local link = type(info) == "table" and info.hyperlink
			if usable(link) and info.itemID then
				local item = seen[link]
				if not item then
					local facts = {pcall(C_Item.GetItemInfo, link)}
					local _, _, _, loc, _, class = try(C_Item.GetItemInfoInstant, link)
					local quest = try(C_Container.GetContainerItemQuestInfo, bag, slot)
					item = {
						id = info.itemID, link = link, bag = bag, slot = slot, count = 0, stacks = 0, icon = info.iconFileID,
						name = usable(info.itemName) and plain(info.itemName) or plain(link):match("%[(.-)%]") or "?",
						quality = info.quality or 1, bound = info.isBound, opens = info.hasLoot,
						worth = not info.hasNoValue and facts[12] ~= 0, minLevel = facts[6], subType = facts[8], loc = loc, class = class,
						starts = type(quest) == "table" and quest.questID or nil, vendor = facts[12], bind = facts[15],
					}
					seen[link] = item
					order[#order + 1] = item
				end
				item.count, item.stacks = item.count + (info.stackCount or 1), item.stacks + 1
				where[bag * 1000 + slot] = item
			end
		end
	end
	for _, item in ipairs(order) do
		item.group, item.why = judge(item, now)
		weigh(item)
		table.insert(result[item.group], item)
		if GROUPS[item.group].frees then free = free + item.stacks end
	end
	for _, key in ipairs(ORDER) do
		table.sort(result[key], function(a, b) return a.name < b.name or a.name == b.name and a.link < b.link end)
	end
	return result, free, where, now.quests
end
end

---------------------------------------------------------------------------
-- The button in the bag window, and the coloured borders on the items
---------------------------------------------------------------------------
local bagWindows = {} -- window -> how far to its left the list goes
local panel, area, content, summary, askButton
local heads, rows, marks = {}, {}, {}
local open = {sell = true, auction = true, destroy = true, ask = true}
local sorted, places, pointed = nil, {}, nil

local function overButton(self)
	GameTooltip:SetOwner(self, "ANCHOR_RIGHT")
	GameTooltip:SetText("Clean up bags", 1, 1, 1)
	GameTooltip:AddLine("Shows what to keep, sell, auction or destroy. It never does any of it for you.", nil, nil, nil, true)
	GameTooltip:AddLine("Right-click: choose your bag and price addons", 0.56, 0.85, 0.79)
	GameTooltip:Show()
end

local function newBagButton(parent, size)
	local button = CreateFrame("Button", nil, parent)
	button:SetSize(size, size)
	button:RegisterForClicks("LeftButtonUp", "RightButtonUp")
	button:SetNormalTexture("Interface\\AddOns\\Sagestone\\icon")
	button:SetHighlightTexture("Interface\\Buttons\\ButtonHilight-Square", "ADD")
	button:SetScript("OnEnter", overButton)
	button:SetScript("OnLeave", function() GameTooltip:Hide() end)
	button:SetScript("OnClick", function(self, which)
		if which ~= "RightButton" then Sagestone_CleanUp() return end
		if MenuUtil then MenuUtil.CreateContextMenu(self, function(_, root)
			addBagChoices(root)
			root:CreateDivider()
			addPriceChoices(root)
		end) end
	end)
	return button
end

-- Every visible child that passes the test, a few levels deep.
local function childrenOf(parent, test, depth, out)
	out = out or {}
	if depth == 0 then return out end
	for _, child in ipairs({parent:GetChildren()}) do
		if not try(child.IsForbidden, child) and child:IsVisible() then
			if test(child) then out[#out + 1] = child else childrenOf(child, test, depth - 1, out) end
		end
	end
	return out
end

-- Baganator: left of the row of buttons that ends with Sort, wherever its theme puts that.
local function placeInBaganator(window, button)
	local at = window.SortButton
	if not (at and at:IsVisible()) then at = window.CloseButton end
	if not (at and at:GetLeft()) then return end
	local others = childrenOf(window, function(child) return child ~= button and child:IsObjectType("Button") end, 2)
	for _ = 1, 8 do
		local before
		for _, other in ipairs(others) do
			local right, y = other:GetRight(), select(2, other:GetCenter())
			if other ~= at and right and y and math.abs(right - at:GetLeft()) < 8 and y < at:GetTop() and y > at:GetBottom() and other:GetWidth() < 60 then
				before = other
			end
		end
		if not before then break end
		at = before
	end
	button:ClearAllPoints()
	button:SetPoint("RIGHT", at, "LEFT", -3, 0)
	button:SetFrameLevel(at:GetFrameLevel())
end

local function addToBaganator()
	local skins = Baganator and Baganator.API and Baganator.API.Skins
	if not skins then return end
	local buttons = {}
	local function placeAll()
		C_Timer.After(0, function()
			for window, button in pairs(buttons) do
				if window:IsVisible() then try(placeInBaganator, window, button) end
			end
		end)
	end
	local function found(details)
		local window = type(details) == "table" and details.regionType == "ButtonFrame" and details.region
		if type(window) ~= "table" or buttons[window] then return end
		for _, tag in ipairs(details.tags or {}) do
			if tag == "backpack" then
				buttons[window], bagWindows[window] = newBagButton(window, 20), 6
				window:HookScript("OnShow", placeAll)
				placeAll()
			end
		end
	end
	for _, details in ipairs(try(skins.GetAllFrames) or {}) do found(details) end
	try(skins.RegisterListener, found)
	local events = Baganator.CallbackRegistry
	if events and events.RegisterCallback then pcall(events.RegisterCallback, events, "ViewComplete", placeAll, "Sagestone") end
end

-- Bagnon builds its row from a list of functions, each returning a button or nothing.
local function addToBagnon()
	local addon = bagnonAddon()
	local list = addon and addon.Inventory and addon.Inventory.MenuButtons
	if type(list) ~= "table" then return end
	local button
	table.insert(list, function(window)
		button = button or newBagButton(window, 20)
		bagWindows[window] = 46 -- its tabs are on this side
		return button
	end)
end

-- The game's own bags: in the title bar, above their sort button, which also hides it with them.
local function addToGame()
	if not BagItemAutoSortButton then return end
	local button = newBagButton(BagItemAutoSortButton, 17)
	button:SetPoint("BOTTOMRIGHT", BagItemAutoSortButton, "TOPRIGHT", -18, 13)
	button:SetFrameLevel(520) -- above the title bar
	for _, name in ipairs({"ContainerFrameCombinedBags", "ContainerFrame1", "ContainerFrame2", "ContainerFrame3", "ContainerFrame4", "ContainerFrame5", "ContainerFrame6"}) do
		if _G[name] then bagWindows[_G[name]] = 6 end
	end
end

local function newMark()
	local mark = CreateFrame("Frame", nil, UIParent)
	mark.sides = {}
	for i, side in ipairs({{"TOPLEFT", "TOPRIGHT"}, {"BOTTOMLEFT", "BOTTOMRIGHT"}, {"TOPLEFT", "BOTTOMLEFT"}, {"TOPRIGHT", "BOTTOMRIGHT"}}) do
		local line = mark:CreateTexture(nil, "OVERLAY")
		line:SetPoint(side[1])
		line:SetPoint(side[2])
		if i <= 2 then line:SetHeight(3) else line:SetWidth(3) end
		mark.sides[i] = line
	end
	return mark
end

local function markItems()
	local used = 0
	for window in pairs(panel and panel:IsVisible() and bagWindows or {}) do
		if window:IsVisible() then
			for _, button in ipairs(childrenOf(window, function(child) return child:IsObjectType("ItemButton") end, 9)) do
				local bag = try(button.GetBagID, button) or button.bag
				local item = type(bag) == "number" and places[bag * 1000 + (button:GetID() or 0)]
				-- Bag addons can show another character in the same window.
				local shown = type(button.BGR) == "table" and button.BGR.itemID or type(button.info) == "table" and button.info.itemID
				if item and not (shown and shown ~= item.id) and not try(button.IsCached, button) then
					used = used + 1
					marks[used] = marks[used] or newMark()
					local mark, color = marks[used], GROUPS[item.group].color
					mark:SetParent(button)
					mark:SetAllPoints(button)
					mark:SetFrameLevel(button:GetFrameLevel() + 5)
					for _, line in ipairs(mark.sides) do line:SetColorTexture(color[1], color[2], color[3]) end
					mark:SetAlpha((not pointed or pointed == item) and 1 or 0.15)
					mark:Show()
				end
			end
		end
	end
	for i = used + 1, #marks do marks[i]:Hide() end
end

---------------------------------------------------------------------------
-- The list
---------------------------------------------------------------------------
local WIDTH, TALLEST, INNER = 330, 470, 278

local drawList -- set below

local function newHead()
	local head = CreateFrame("Button", nil, content)
	head:SetSize(INNER, 24)
	head:SetHighlightTexture("Interface\\QuestFrame\\UI-QuestTitleHighlight", "ADD")
	head.bar = head:CreateTexture(nil, "ARTWORK")
	head.bar:SetPoint("LEFT")
	head.bar:SetSize(3, 18)
	head.text = newText(head, "GameFontNormal")
	head.text:SetPoint("LEFT", 10, 0)
	head.sign = newText(head, "GameFontHighlightSmall", SOFT)
	head.sign:SetPoint("RIGHT", -4, 0)
	head:SetScript("OnClick", function(self)
		open[self.key] = not open[self.key]
		PlaySound(SOUNDKIT.IG_MAINMENU_OPTION_CHECKBOX_ON)
		drawList()
	end)
	return head
end

local function newRow()
	local row = CreateFrame("Button", nil, content)
	row:SetSize(INNER, 32)
	row:SetHighlightTexture("Interface\\QuestFrame\\UI-QuestTitleHighlight", "ADD")
	row.icon = row:CreateTexture(nil, "ARTWORK")
	row.icon:SetPoint("LEFT", 10, 0)
	row.icon:SetSize(24, 24)
	row.icon:SetTexCoord(0.07, 0.93, 0.07, 0.93)
	row.total = newText(row, "GameFontHighlightSmall", GOLD, 62)
	row.total:SetJustifyH("RIGHT")
	row.total:SetPoint("RIGHT", -4, 7)
	row.name = newText(row, "GameFontHighlight", WHITE, INNER - 46)
	row.name:SetPoint("LEFT", row.icon, "RIGHT", 7, 7)
	row.name:SetMaxLines(1)
	row.why = newText(row, "GameFontHighlightSmall", SOFT, INNER - 46)
	row.why:SetPoint("LEFT", row.icon, "RIGHT", 7, -7)
	row.why:SetMaxLines(1)
	row:SetScript("OnEnter", function(self)
		pointed = self.item
		markItems()
		GameTooltip:SetOwner(self, "ANCHOR_RIGHT")
		if pcall(GameTooltip.SetBagItem, GameTooltip, self.item.bag, self.item.slot) then
			GameTooltip:AddLine(self.item.why, 0.56, 0.85, 0.79, true) -- in full, if the row cut it off
			if self.item.price then GameTooltip:AddLine(self.item.price, 0.56, 0.85, 0.79, true) end
			GameTooltip:Show()
		end
	end)
	row:SetScript("OnLeave", function()
		pointed = nil
		markItems()
		GameTooltip:Hide()
	end)
	row:SetScript("OnClick", function(self)
		if HandleModifiedItemClick then HandleModifiedItemClick(self.item.link) end
	end)
	return row
end

function drawList()
	local free, ready
	pointed = nil
	sorted, free, places, ready = sortBags()
	summary:SetText((free == 0 and "Nothing to clear out." or free == 1 and "1 slot to free." or free .. " slots to free.")
		.. (ready and "" or questDB and " Still reading quests, so quest items aren't checked yet." or " Without Questie, quest items can't be checked."))
	local y, h, n = 0, 0, 0
	for _, key in ipairs(ORDER) do
		local items = sorted[key]
		if #items > 0 then
			h = h + 1
			heads[h] = heads[h] or newHead()
			local head, color = heads[h], GROUPS[key].color
			head.key = key
			local total = 0
			for _, item in ipairs(items) do total = total + (item.total or 0) end
			head.text:SetText(GROUPS[key].name .. " (" .. #items .. ")" .. (total > 0 and ": about " .. money(total) or ""))
			head.bar:SetColorTexture(color[1], color[2], color[3])
			paint(head.text, color)
			head.sign:SetText(open[key] and "Hide" or "Show")
			head:SetPoint("TOPLEFT", 0, -y)
			head:Show()
			y = y + 24
			for _, item in ipairs(open[key] and items or {}) do
				n = n + 1
				rows[n] = rows[n] or newRow()
				local row, _, look = rows[n], itemLook(item.link)
				row.item = item
				row.icon:SetTexture(item.icon)
				row.name:SetText(item.name .. (item.count > 1 and " x" .. item.count or "") .. (item.stacks > 1 and " (" .. item.stacks .. " slots)" or ""))
				paint(row.name, look)
				row.total:SetText(item.total and money(item.total) or "")
				row.name:SetWidth(INNER - 46 - (item.total and 66 or 0))
				row.why:SetText(item.why)
				row:SetPoint("TOPLEFT", 0, -y)
				row:Show()
				y = y + 32
			end
			y = y + 6
		end
	end
	for i = h + 1, #heads do heads[i]:Hide() end
	for i = n + 1, #rows do rows[i]:Hide() end
	content:SetHeight(math.max(1, y))

	local unsure = #sorted.ask
	askButton:SetShown(unsure > 0)
	askButton:SetText(unsure == 1 and "Ask Sagestone about it" or "Ask Sagestone about " .. (unsure > MAX_ASKED and "the first " .. MAX_ASKED or "these " .. unsure))
	local top, bottom = 42 + summary:GetStringHeight() + 10, unsure > 0 and 50 or 16
	area:SetPoint("TOPLEFT", 16, -top)
	area:SetPoint("BOTTOMRIGHT", -36, bottom)
	panel:SetHeight(math.min(TALLEST, top + math.max(40, y) + bottom))
	markItems()
end

-- One question for everything the addon couldn't decide.
local function askUnsure()
	if InCombatLockdown() then complain("Sagestone can't be used in combat.") return end
	local items, objectives = sorted.ask, readObjectives()
	local question = "What should I do with " .. (#items == 1 and "this item" or "these " .. math.min(#items, MAX_ASKED) .. " items") .. " from my bags?"
	local parts, unknownQuest = {"Question: " .. question, "For each one: keep, sell to a vendor, auction or destroy, and why. If you aren't sure, say keep."}, false
	for i = 1, math.min(#items, MAX_ASKED) do
		local item = items[i]
		parts[#parts + 1] = "\nItem in my bags (ID " .. item.id .. ", I have " .. item.count .. (item.bound and ", soulbound" or "") .. "):\n" .. tooltipText(item.link)
		parts[#parts + 1] = "The addon wasn't sure: " .. item.why
		if not item.bound then parts[#parts + 1] = priceNote(item.id, item.link) end
		local _, lines, unknown = questCheck(item.id, item.name, item.class, objectives)
		if #lines > 0 then parts[#parts + 1] = table.concat(lines, "\n") end
		unknownQuest = unknownQuest or unknown and item.class == 12
	end
	if #items > MAX_ASKED then parts[#parts + 1] = "\n(" .. #items - MAX_ASKED .. " more items not listed.)" end
	local ids = unknownQuest and completedIDs()
	if ids then parts[#parts + 1] = "\nIf you find which quest an item belongs to, these are the IDs of every quest I have completed: " .. ids end
	parts[#parts + 1] = character()
	if not frame then build() end
	payload = wrap(newID(), table.concat(parts, "\n"))
	hovered, fromChat = nil, false
	showCopy(question, nil, false)
end

local function buildPanel()
	panel = CreateFrame("Frame", "SagestoneCleanup", UIParent)
	panel:Hide()
	panel:SetSize(WIDTH, TALLEST)
	panel:SetFrameStrata("HIGH")
	panel:SetToplevel(true)
	panel:SetClampedToScreen(true)
	panel:EnableMouse(true)
	CreateFrame("Frame", nil, panel, "DialogBorderDarkTemplate"):SetAllPoints()
	tinsert(UISpecialFrames, "SagestoneCleanup")
	local title = newText(panel, "GameFontNormalMed2", GOLD)
	title:SetPoint("TOPLEFT", 18, -16)
	title:SetText("Clean up bags")
	local close = CreateFrame("Button", nil, panel, "UIPanelCloseButton")
	close:SetPoint("TOPRIGHT", -8, -8)
	close:SetScript("OnClick", function() panel:Hide() end)
	summary = newText(panel, "GameFontHighlight", SOFT, WIDTH - 36)
	summary:SetPoint("TOPLEFT", 18, -40)
	area = CreateFrame("ScrollFrame", nil, panel, "ScrollFrameTemplate")
	content = CreateFrame("Frame", nil, area)
	content:SetSize(INNER, 1)
	area:SetScrollChild(content)
	askButton = CreateFrame("Button", nil, panel, "UIPanelButtonTemplate")
	askButton:SetSize(WIDTH - 32, 26)
	askButton:SetPoint("BOTTOMLEFT", 16, 16)
	askButton:SetScript("OnClick", askUnsure)

	-- Follows your bags while it's open, and closes with them.
	panel:RegisterEvent("BAG_UPDATE_DELAYED")
	panel:SetScript("OnEvent", function() if panel:IsVisible() then drawList() end end)
	local wait = 0
	panel:SetScript("OnUpdate", function(_, passed)
		wait = wait + passed
		if wait < 0.4 then return end
		wait = 0
		if panel.window and not panel.window:IsVisible() then panel:Hide() return end
		if panel.waiting and indexReady then panel.waiting = false drawList() end
		markItems()
	end)
	panel:SetScript("OnShow", function() PlaySound(SOUNDKIT.IG_QUEST_LOG_OPEN) end)
	panel:SetScript("OnHide", function()
		pointed = nil
		markItems()
		PlaySound(SOUNDKIT.IG_QUEST_LOG_CLOSE)
	end)
end

function Sagestone_CleanUp()
	if panel and panel:IsShown() then panel:Hide() return end
	if InCombatLockdown() then complain("Sagestone can't be used in combat.") return end
	if not panel then buildPanel() end
	panel.window = nil
	for window in pairs(bagWindows) do
		-- With separate bags open, go next to the one furthest to the left.
		if window:IsVisible() and window:GetLeft() and (not panel.window or window:GetLeft() < panel.window:GetLeft()) then panel.window = window end
	end
	panel:ClearAllPoints()
	local window = panel.window
	if not window then
		panel:SetPoint("CENTER")
	elseif window:GetLeft() * window:GetEffectiveScale() > (WIDTH + bagWindows[window]) * panel:GetEffectiveScale() then
		panel:SetPoint("TOPRIGHT", window, "TOPLEFT", -bagWindows[window], 0)
	else
		panel:SetPoint("TOPLEFT", window, "TOPRIGHT", 6, 0)
	end
	panel.waiting = not indexReady
	panel:Show()
	drawList()
	-- Items of your sets that the game hadn't loaded yet have a level by now.
	C_Timer.After(1.5, function() if panel:IsVisible() and not pointed then drawList() end end)
end

function startCleanup()
	try(addToBaganator)
	try(addToBagnon)
	try(addToGame)
	local watcher = CreateFrame("Frame")
	watcher:RegisterEvent("TRADE_SKILL_LIST_UPDATE")
	watcher:SetScript("OnEvent", learnRecipes)
end
end

---------------------------------------------------------------------------
-- Startup
---------------------------------------------------------------------------
-- Your keys from before 0.17.0, which WoW saved under other names. See app/src/old.rs for when this can go.
local function moveKeys()
	if InCombatLockdown and InCombatLockdown() then return end -- the next login does it
	local moved
	for _, what in ipairs({"HOVER", "OPEN"}) do
		local keys = {GetBindingKey("ASKCLAUDE_" .. what)}
		if not GetBindingKey("SAGESTONE_" .. what) then
			for _, key in ipairs(keys) do moved = SetBinding(key, "SAGESTONE_" .. what) or moved end
		end
	end
	if moved then SaveBindings(GetCurrentBindingSet()) end
end

local loader = CreateFrame("Frame")
loader:RegisterEvent("ADDON_LOADED")
loader:SetScript("OnEvent", function(self, _, name)
	if name ~= "Sagestone" then return end
	self:UnregisterEvent("ADDON_LOADED")
	SagestoneDB = SagestoneDB or {}
	SagestoneDB.model, SagestoneDB.effort, SagestoneDB.picked = nil, nil, nil -- chosen in the app since 0.11.0
	SagestoneDB.pos, SagestoneDB.screen = nil, nil -- from older versions
	-- Give Questie time to finish its own startup first.
	C_Timer.After(15, buildQuestIndex)
	C_Timer.After(20, loadBagnonNames)
	startCleanup()
	C_Timer.After(3, function() try(moveKeys) end)
	-- Shift+click. Either name may be the one the game uses.
	if ChatFrameUtil and ChatFrameUtil.InsertLink then hooksecurefunc(ChatFrameUtil, "InsertLink", insertLink) end
	if ChatEdit_InsertLink then hooksecurefunc("ChatEdit_InsertLink", insertLink) end
	watchLinks()
	-- Ctrl+click.
	if HandleModifiedItemClick then
		hooksecurefunc("HandleModifiedItemClick", function(link)
			if IsControlKeyDown() then insertLink(link) end
		end)
	end
end)

SLASH_SAGESTONE1 = "/ss"
SlashCmdList.SAGESTONE = function(msg)
	msg = trim(msg or ""):lower()
	if msg == "hover" then Sagestone_AskHovered()
	elseif msg == "clean" or msg == "cleanup" then Sagestone_CleanUp()
	else Sagestone_Open() end
end
