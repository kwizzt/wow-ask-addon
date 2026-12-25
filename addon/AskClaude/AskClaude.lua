-- Ask Claude: builds a marked block of text for you to copy. The Ask Claude app
-- answers it over the game. It never touches the network or the clipboard itself.

BINDING_NAME_ASKCLAUDE_HOVER = "Ask about item, or type"
BINDING_NAME_ASKCLAUDE_OPEN = "Type a question"

local HOVER_QUESTION = "What is this item for, and can I safely destroy or sell it? If it is left over from a quest, use the quest check below."
local GEAR_QUESTION = "Is this an upgrade for any of my equipment sets? Give one verdict for each set heading under the item, with what I'd gain and lose."
local WORN_QUESTION = "Is this an upgrade over what I'm wearing? Say what I'd gain and lose."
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
	AskClaudeDB.count = ((AskClaudeDB.count or 0) + 1) % 1000
	return string.format("%d%03d", time(), AskClaudeDB.count)
end

local function wrap(id, body)
	body = trim(body)
	return string.format("[[WOWASK:v1:%s:%d:%s]]\n%s\n[[/WOWASK]]", id, #body, checksum(body), body)
end

---------------------------------------------------------------------------
-- The code on screen: black and white squares in the top left corner, shown
-- for a moment so the app can read a question without copy and paste.
-- Row 1 is a header, the other rows are data, 8 squares to a byte.
---------------------------------------------------------------------------
local COLS, ROWS, CELL = 96, 72, 4 -- CELL is in real screen pixels
local PAGE = COLS / 8 * (ROWS - 1)
local PAGE_TIME = 0.12
local code, cells

local function two(n) return string.char(math.floor(n / 256) % 256, n % 256) end

local function codePages(text)
	local pages, total = {}, math.ceil(#text / PAGE)
	for i = 1, total do
		local data = text:sub((i - 1) * PAGE + 1, i * PAGE)
		local info = two(AskClaudeDB.count or 0) .. string.char(i, total) .. two(#data)
		pages[i] = "\165\090WA" .. info .. two(sum(info .. data)) .. data
	end
	return pages
end

local function drawPage(page)
	for i = 1, COLS * ROWS / 8 do
		local byte = page:byte(i) or 0
		for bit = 8, 1, -1 do
			cells[(i - 1) * 8 + bit]:SetShown(byte % 2 == 1)
			byte = math.floor(byte / 2)
		end
	end
end

local function buildCode()
	code = CreateFrame("Frame", nil, UIParent)
	code:Hide()
	code:SetFrameStrata("TOOLTIP")
	code:SetIgnoreParentScale(true)
	code:SetIgnoreParentAlpha(true)
	code:SetPoint("TOPLEFT")
	code:SetSize(COLS * CELL, ROWS * CELL)
	local back = code:CreateTexture(nil, "BACKGROUND")
	back:SetAllPoints()
	back:SetColorTexture(0, 0, 0)
	cells = {}
	for row = 0, ROWS - 1 do
		for col = 0, COLS - 1 do
			local cell = code:CreateTexture(nil, "ARTWORK")
			cell:SetColorTexture(1, 1, 1)
			cell:SetSize(CELL, CELL)
			cell:SetPoint("TOPLEFT", col * CELL, -row * CELL)
			cells[#cells + 1] = cell
		end
	end
end

-- Returns false if the text is too long to show.
local function showCode(text)
	local pages = codePages(text)
	if #pages > 40 then return false end
	if not code then buildCode() end
	local _, height = GetPhysicalScreenSize()
	code:SetScale(768 / height) -- one unit is now one real pixel
	local step, last, elapsed = 1, #pages * (#pages > 8 and 2 or 3), 0
	drawPage(pages[1])
	code:SetScript("OnUpdate", function(self, passed)
		elapsed = elapsed + passed
		if elapsed < PAGE_TIME then return end
		elapsed, step = 0, step + 1
		if step > last then self:Hide() else drawPage(pages[(step - 1) % #pages + 1]) end
	end)
	code:Show()
	return true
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
	if GetLibQuestieDB then questDB = try(GetLibQuestieDB, 6, "AskClaude") else questDB = LibQuestieDB end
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

-- Returns a one-line verdict and the lines that explain it.
local function questCheck(id, itemName, classID)
	local log, lines = readQuestLog(), {}
	local has, total = {}, 0
	-- The quest log itself comes first: it also covers quests the database lacks.
	for quest, title in pairs(log) do
		for _, o in ipairs(try(C_QuestLog.GetQuestObjectives, quest) or {}) do
			if usable(o.text) and itemName ~= "" and plain(o.text):lower():find(itemName:lower(), 1, true) then
				has.log = title
				lines[#lines + 1] = string.format("- %s (quest %d): %s, in my quest log now", title, quest, plain(o.text))
			end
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
	return verdict, lines, total == 0 and not has.log
end

local function completedIDs()
	local ids = try(C_QuestLog and C_QuestLog.GetAllCompletedQuestIDs)
	if type(ids) ~= "table" or #ids == 0 then return nil end
	table.sort(ids)
	return table.concat(ids, " ", 1, math.min(#ids, 2000))
end

local quickCheck -- the verdict for the window, set while a question is built

local function describeQuestUse(link, id, parts)
	local instant = (C_Item and C_Item.GetItemInfoInstant) or GetItemInfoInstant
	local _, _, _, _, _, classID = try(instant, link)
	local name = try(C_Item and C_Item.GetItemNameByID, id)
	local verdict, lines, unknown = questCheck(id, usable(name) and plain(name) or "", classID)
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
	local choice = AskClaudeDB.sets and AskClaudeDB.sets[set.name]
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

local function describeItem(link, parts)
	local id = idOf(link)
	local text = tooltipText(link)
	parts[#parts + 1] = "\nLinked item (ID " .. (id or "?") .. "):\n" .. text
	if id then hoverNotes(id, text, parts) end
	local slots = slotsFor(link)
	if not slots then
		if id then describeQuestUse(link, id, parts) end
		return
	end

	local covered = {} -- item ID -> the sets already described with it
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

local function describeQuest(link, parts)
	local id = tonumber(link:match("quest:(%d+)"))
	parts[#parts + 1] = "\nLinked quest (ID " .. (id or "?") .. "):\n" .. tooltipText(link)
	if not (id and C_QuestLog) then return end
	for _, o in ipairs(try(C_QuestLog.GetQuestObjectives, id) or {}) do
		if usable(o.text) then
			parts[#parts + 1] = "Objective: " .. plain(o.text) .. (o.finished and " (done)" or "")
		end
	end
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

-- Bags and banks as Syndicator (Baganator's data addon) last saw them, for every
-- character it has recorded and only through its public functions.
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

-- {name = "Anna (this character)" or "Bert (Mage alt)", bags = ..., bank = ...}, this one first.
local function characters()
	local api = Syndicator and Syndicator.API
	if not api then return nil, "not available (Baganator or Syndicator isn't loaded)" end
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
			local token = info.className or "?"
			local class = LOCALIZED_CLASS_NAMES_MALE and LOCALIZED_CLASS_NAMES_MALE[token] or token
			local far = info.realmNormalized ~= here.realmNormalized and ", another realm"
				or info.faction ~= here.faction and ", other faction" or ""
			add(list, record, called(info) .. " (" .. class .. " alt" .. far .. ")")
		end
	end
	return list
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
			if count > 0 then out[#out + 1] = count .. " in " .. place .. " of " .. who.name end
		end
	end
	local name = try(C_Item and C_Item.GetItemNameByID, id)
	return "\nWhere I have " .. (usable(name) and plain(name) or "this item") .. ": " .. (#out > 0 and table.concat(out, ", ") or "nowhere in recorded bags or banks")
end

-- The app looks for the first line of this, to send only the newest copy to Claude.
local function storage()
	local out = {"\nWhat I have stored (banks as of each character's last visit):"}
	local list, problem = characters()
	for _, who in ipairs(list or {}) do
		out[#out + 1] = "Bags of " .. who.name .. ": " .. countItems(who.bags)
		out[#out + 1] = "Bank of " .. who.name .. ": " .. countItems(who.bank)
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
				local place = AskClaudeDB.storage and idOf(target) and whereIs(idOf(target))
				if place then parts[#parts + 1] = place end
			elseif kind == "quest" then
				describeQuest(target, parts)
			else
				parts[#parts + 1] = "\nLinked " .. kind .. " (ID " .. id .. "):\n" .. tooltipText(target)
			end
		end
	end
	parts[#parts + 1] = character()
	if AskClaudeDB.storage and typed then parts[#parts + 1] = storage() end
	return table.concat(parts, "\n")
end

---------------------------------------------------------------------------
-- The small box: type a question, or press Ctrl+C to send one.
-- The conversation itself is in the app's window, over the game.
---------------------------------------------------------------------------
local TYPE_WIDTH, TYPE_HEIGHT, COPY_WIDTH = 500, 152, 380
local GOLD, WHITE, SOFT = {1, 0.82, 0}, {1, 1, 1}, {0.75, 0.72, 0.65}
local GREEN, YELLOW = {0.25, 1, 0.25}, {1, 0.9, 0.3}
local BOOK = "Interface\\Icons\\INV_Misc_Book_09"
local ASK_HINT = "Type a question. Shift+click or Ctrl+click an item to link it."
local SENT_HINT = "If no answer opened, press Send to copy your last question instead."

local frame, typing, box, scroll, hint -- the box and its typing side
local copying, copyBox, itemIcon, itemEdge, itemName, asked, checkCard, checkHead, checkText, press, bigText
local payload = ""
local fromTyping = false -- whether Esc goes back to a typed question
local unanswered -- the last question sent by code on screen, in case the app missed it
local lastLink, lastLinkTime

local function complain(text) UIErrorsFrame:AddMessage(text, 1, 0.1, 0.1) end

-- The choices the app accepts. Nothing picked means the app's own settings apply.
local MODELS = {{"haiku", "Haiku"}, {"sonnet", "Sonnet"}, {"opus", "Opus"}}
local EFFORTS = {{"low", "Low"}, {"medium", "Medium"}, {"high", "High"}, {"xhigh", "Xhigh"}, {"max", "Max"}}

local function nameOf(list, value)
	for _, choice in ipairs(list) do
		if choice[1] == value then return choice[2] end
	end
end

local function choiceText()
	local model, effort = nameOf(MODELS, AskClaudeDB.model), nameOf(EFFORTS, AskClaudeDB.effort)
	if model and effort then return model .. ", " .. effort:lower() end
	return model or (effort and effort .. " effort") or "App settings"
end

-- The first line of the block, read by the app and not passed on to Claude.
local function choiceLine()
	local out = {}
	if nameOf(MODELS, AskClaudeDB.model) then out[#out + 1] = "model=" .. AskClaudeDB.model end
	if nameOf(EFFORTS, AskClaudeDB.effort) then out[#out + 1] = "effort=" .. AskClaudeDB.effort end
	return #out > 0 and ("Options: " .. table.concat(out, " ") .. "\n") or ""
end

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
	if not link then return BOOK, GOLD, "Your question", trim(plain(question)) end
	local icon, color = itemLook(link)
	local name = question:match("|Hitem:.-|h%[?(.-)%]?|h") or "?"
	-- The item is named above, so leave it out of the wording.
	local words = trim(plain(trim((question:gsub("|c[^|]*|Hitem:.-|h.-|h|r", "", 1)))))
	if words:find(GEAR_QUESTION, 1, true) then words = "Is this an upgrade for my sets?"
	elseif words:find(WORN_QUESTION, 1, true) then words = "Is this an upgrade?"
	elseif words:find(HOVER_QUESTION, 1, true) then words = "What is this for, and can I get rid of it?" end
	return icon, color, name, words
end

local function refreshHint()
	local missed = unanswered and GetTime() - unanswered.time < 120
	hint:SetText(missed and SENT_HINT or ASK_HINT)
	hint:SetShown(box:GetText() == "")
end

local function showTyping()
	copying:Hide()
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
		local head, rest = verdict:match("^([%u%s]+)%.%s*(.*)$")
		head = head and head:sub(1, 1) .. head:sub(2):lower() or "Quick check"
		checkHead:SetText(head)
		paint(checkHead, verdict:find("^KEEP") and YELLOW or verdict:find("^PROBABLY SAFE") and GREEN or WHITE)
		checkText:SetText(rest or verdict)
		local height = 10 + checkHead:GetStringHeight() + 3 + checkText:GetStringHeight() + 10
		checkCard:SetHeight(height)
		checkCard:SetPoint("TOPLEFT", 16, -y)
		y = y + height + 10
	end
	press:SetPoint("TOPLEFT", 16, -y)
	frame:SetSize(COPY_WIDTH, y + 60 + 16)

	typing:Hide()
	copying:Show()
	frame:Show()
	selectPayload()
end

local function ask(question, typed)
	if InCombatLockdown() then complain("Ask Claude can't be used in combat.") return end
	quickCheck = nil
	payload = wrap(newID(), choiceLine() .. buildBody(question, typed))
	hovered, unanswered = nil, nil
	if AskClaudeDB.screen and showCode(payload) then
		unanswered = {question = question, payload = payload, verdict = quickCheck, time = GetTime()}
		if quickCheck then DEFAULT_CHAT_FRAME:AddMessage("Ask Claude quick check: " .. quickCheck, 1, 0.82, 0) end
		box:SetText("")
		frame:Hide()
		return
	end
	showCopy(question, quickCheck, typed)
end

local function send()
	local question = box:GetText()
	if trim(plain(question)) ~= "" then
		ask(question, true)
	elseif unanswered then
		payload = unanswered.payload
		showCopy(unanswered.question, unanswered.verdict, false)
		unanswered = nil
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

local function buildTyping()
	typing = CreateFrame("Frame", nil, frame)
	typing:SetAllPoints()
	local title = newText(typing, "GameFontNormalMed2", GOLD)
	title:SetPoint("TOPLEFT", 18, -14)
	title:SetText("Ask Claude")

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
	check:SetChecked(AskClaudeDB.storage and true or false)
	check:SetScript("OnClick", function(self)
		AskClaudeDB.storage = self:GetChecked() and true or false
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

	local menu = CreateFrame("DropdownButton", nil, typing, "WowStyle1DropdownTemplate")
	menu:SetWidth(150)
	menu:SetPoint("RIGHT", button, "LEFT", -8, 0)
	menu:SetSelectionText(choiceText)
	menu:SetupMenu(function(_, root)
		root:CreateRadio("Use the app's settings", function()
			return not (AskClaudeDB.model or AskClaudeDB.effort)
		end, function() AskClaudeDB.model, AskClaudeDB.effort = nil, nil end)
		for _, group in ipairs({{"Model", "model", MODELS}, {"Thinking effort", "effort", EFFORTS}}) do
			local title, key, list = unpack(group)
			root:CreateDivider()
			root:CreateTitle(title)
			for _, choice in ipairs(list) do
				root:CreateRadio(choice[2], function(v) return AskClaudeDB[key] == v end,
					function(v) AskClaudeDB[key] = v end, choice[1])
			end
		end
		local sets = equipmentSets()
		if #sets > 0 then
			root:CreateDivider()
			root:CreateTitle("Compare gear with")
		end
		for _, set in ipairs(sets) do
			root:CreateCheckbox(set.name, function() return isCompared(set) end, function()
				local compared = isCompared(set)
				AskClaudeDB.sets = AskClaudeDB.sets or {}
				AskClaudeDB.sets[set.name] = not compared
			end)
		end
		root:CreateDivider()
		root:CreateTitle("Sending")
		root:CreateCheckbox("Send without copying (test)", function() return AskClaudeDB.screen end,
			function() AskClaudeDB.screen = not AskClaudeDB.screen end)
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

local function build()
	frame = CreateFrame("Frame", "AskClaudeFrame", UIParent)
	frame:Hide()
	CreateFrame("Frame", nil, frame, "DialogBorderDarkTemplate"):SetAllPoints()
	local spot = AskClaudeDB.spot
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
		AskClaudeDB.spot = {x, y}
		self:ClearAllPoints()
		self:SetPoint("TOP", UIParent, "BOTTOMLEFT", x, y)
	end)
	frame:SetScript("OnShow", function() PlaySound(SOUNDKIT.IG_QUEST_LOG_OPEN) end)
	frame:SetScript("OnHide", function() PlaySound(SOUNDKIT.IG_QUEST_LOG_CLOSE) end)
	tinsert(UISpecialFrames, "AskClaudeFrame")
	buildTyping()
	buildCopying()
end

function AskClaude_Open()
	if not frame then build() end
	showTyping()
end

-- One key for both: over an item it asks about it, anywhere else you can type.
function AskClaude_AskHovered()
	local link
	if TooltipUtil and TooltipUtil.GetDisplayedItem then
		local _, l = try(TooltipUtil.GetDisplayedItem, GameTooltip)
		link = l
	end
	if not usable(link) and GameTooltip.GetItem then
		local _, l = try(GameTooltip.GetItem, GameTooltip)
		link = l
	end
	if not (usable(link) and GameTooltip:IsShown()) then AskClaude_Open() return end
	local lines = {}
	for i = 2, try(GameTooltip.NumLines, GameTooltip) or 0 do
		local left = _G["GameTooltipTextLeft" .. i]
		local text = left and trim(plain(try(left.GetText, left)))
		if text and text ~= "" then lines[#lines + 1] = text end
	end
	if not frame then build() end
	C_Timer.After(0, function()
		hovered = {id = idOf(link), lines = lines}
		local question = HOVER_QUESTION
		if slotsFor(link) then
			question = #comparedSets() > 0 and GEAR_QUESTION or WORN_QUESTION
		end
		ask(link .. " " .. question, false)
	end)
end

---------------------------------------------------------------------------
-- Startup
---------------------------------------------------------------------------
local loader = CreateFrame("Frame")
loader:RegisterEvent("ADDON_LOADED")
loader:SetScript("OnEvent", function(self, _, name)
	if name ~= "AskClaude" then return end
	self:UnregisterEvent("ADDON_LOADED")
	AskClaudeDB = AskClaudeDB or {}
	AskClaudeDB.pos = nil -- where the old, bigger window was
	-- Give Questie time to finish its own startup first.
	C_Timer.After(15, buildQuestIndex)
	-- Shift+click. Either name may be the one the game uses.
	if ChatFrameUtil and ChatFrameUtil.InsertLink then hooksecurefunc(ChatFrameUtil, "InsertLink", insertLink) end
	if ChatEdit_InsertLink then hooksecurefunc("ChatEdit_InsertLink", insertLink) end
	-- Ctrl+click.
	if HandleModifiedItemClick then
		hooksecurefunc("HandleModifiedItemClick", function(link)
			if IsControlKeyDown() then insertLink(link) end
		end)
	end
end)

SLASH_ASKCLAUDE1 = "/askclaude"
SLASH_ASKCLAUDE2 = "/claude"
SlashCmdList.ASKCLAUDE = function(msg)
	if trim(msg or ""):lower() == "hover" then AskClaude_AskHovered() else AskClaude_Open() end
end
