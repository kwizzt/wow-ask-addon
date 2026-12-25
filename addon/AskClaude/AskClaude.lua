-- Ask Claude: builds a marked block of text for you to copy, and shows the
-- reply you paste back. It never touches the network or the clipboard itself.

BINDING_NAME_ASKCLAUDE_HOVER = "Ask about item"
BINDING_NAME_ASKCLAUDE_OPEN = "Open Ask Claude"

local HOVER_QUESTION = "What is this item for, and can I safely destroy or sell it? If it is left over from a quest, use the quest check below."
local GEAR_QUESTION = "Is this an upgrade for any of my equipment sets? Give a separate verdict for each set, with what I'd gain and lose."
local WORN_QUESTION = "Is this an upgrade over what I'm wearing? Say what I'd gain and lose."
local MAX_LINKS = 5
local MAX_STORED = 200 -- different items listed per bags or bank

local frame, box, scroll, log, status, sendButton
local state = "ask" -- "ask" = typing, "copy" = waiting for Ctrl+C
local payload = ""
local lastLink, lastLinkTime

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

local function checksum(s)
	local h = 7
	for i = 1, #s do h = (h * 31 + s:byte(i)) % 65521 end
	return string.format("%04x", h)
end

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
		local name = try(C_EquipmentSet.GetEquipmentSetInfo, setID)
		local ids = try(C_EquipmentSet.GetItemIDs, setID)
		if usable(name) and type(ids) == "table" then
			local items = {}
			for slot, id in pairs(ids) do
				-- 0, 1 and negative values mean an empty or ignored slot.
				if type(id) == "number" and id > 1 then items[slot] = id end
			end
			sets[#sets + 1] = {name = plain(name), items = items}
		end
	end
	return sets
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
	for _, set in ipairs(equipmentSets()) do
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
	for _, set in ipairs(equipmentSets()) do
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

-- Bags and bank as Syndicator (Baganator's data addon) last saw them.
-- Only this character, and only through Syndicator's public functions.
local function countItems(containers)
	local counts, names, order = {}, {}, {}
	for _, bag in pairs(type(containers) == "table" and containers or {}) do
		for _, slot in pairs(type(bag) == "table" and (bag.slots or bag) or {}) do
			local id = type(slot) == "table" and slot.itemID
			if id then
				if not counts[id] then
					local name = usable(slot.itemLink) and plain(slot.itemLink):match("%[(.-)%]")
					name = name or try(C_Item and C_Item.GetItemNameByID, id)
					counts[id], names[id] = 0, usable(name) and plain(name) or ("item " .. id)
					order[#order + 1] = id
				end
				counts[id] = counts[id] + (slot.itemCount or 1)
			end
		end
	end
	table.sort(order, function(a, b) return names[a] < names[b] end)
	local out = {}
	for i, id in ipairs(order) do
		if i > MAX_STORED then
			out[#out + 1] = (#order - MAX_STORED) .. " more not listed"
			break
		end
		out[#out + 1] = names[id] .. (counts[id] > 1 and (" x" .. counts[id]) or "")
	end
	return table.concat(out, ", ")
end

local function storage()
	local api = Syndicator and Syndicator.API
	if not api then return "\nBags and bank: not available (Syndicator isn't loaded)." end
	local key = try(api.GetCurrentCharacter)
	local record = key and try(api.GetByCharacterFullName, key)
	if type(record) ~= "table" then return "\nBags and bank: not available yet." end
	local bags, bank = countItems(record.bags), countItems(record.bankTabs)
	if bank == "" then bank = countItems(record.bank) end
	return "\nIn bags: " .. (bags ~= "" and bags or "nothing recorded")
		.. "\nIn bank (as of the last visit): " .. (bank ~= "" and bank or "nothing recorded")
end

local function buildBody(question)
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
			elseif kind == "quest" then
				describeQuest(target, parts)
			else
				parts[#parts + 1] = "\nLinked " .. kind .. " (ID " .. id .. "):\n" .. tooltipText(target)
			end
		end
	end
	parts[#parts + 1] = character()
	if AskClaudeDB.storage then parts[#parts + 1] = storage() end
	return table.concat(parts, "\n")
end

---------------------------------------------------------------------------
-- Window
---------------------------------------------------------------------------
local function setStatus(text) status:SetText(text) end

local function addLines(who, text, r, g, b)
	log:AddMessage(who, r, g, b)
	for line in (text .. "\n"):gmatch("(.-)\n") do
		log:AddMessage(line == "" and " " or line, 1, 1, 1)
	end
	log:AddMessage(" ")
	log:ScrollToBottom()
end

local function toAsk(message)
	state, payload = "ask", ""
	box:SetText("")
	sendButton:SetText("Send")
	setStatus(message or "Type a question. Shift+click or Ctrl+click items to link them.")
end

local function selectPayload()
	box:SetText(payload)
	box:SetFocus()
	box:SetCursorPosition(0)
	box:HighlightText()
end

local function send()
	if state == "copy" then selectPayload() return end
	if InCombatLockdown() then setStatus("Not while you're in combat.") return end
	local question = box:GetText()
	if trim(plain(question)) == "" then setStatus("Type a question first.") return end
	quickCheck = nil
	payload = wrap(newID(), buildBody(question))
	hovered = nil
	state = "copy"
	addLines("You", question, 1, 0.82, 0)
	if quickCheck then addLines("Quick check", quickCheck, 0.4, 0.8, 1) end
	sendButton:SetText("Select again")
	setStatus("|cff40ff40Press Ctrl+C now|r  (Esc to cancel)")
	selectPayload()
end

-- Returns true if the box holds a reply, complete or still arriving.
local function readReply(text)
	text = text:gsub("\r", "")
	local start = text:find("[[WOWANS:v1:", 1, true)
	if not start then return false end
	local body = text:sub(start):match("^%[%[WOWANS:v1:%d+%]%]\n?(.-)\n?%[%[/WOWANS%]%]")
	if not body then
		setStatus("That reply looks cut off. Copy it again and paste.")
		return true
	end
	addLines("Claude", trim(body:gsub("||", "/"):gsub("|", "/")), 0.85, 0.55, 0.4)
	toAsk()
	box:ClearFocus()
	return true
end

local function insertLink(link)
	if not (box and frame:IsShown() and box:HasFocus() and state == "ask" and usable(link)) then return end
	if link == lastLink and GetTime() == lastLinkTime then return end
	lastLink, lastLinkTime = link, GetTime()
	box:Insert(link .. " ")
	-- The normal click can also open these; close them since we used the click.
	C_Timer.After(0, function()
		if StackSplitFrame and StackSplitFrame:IsShown() then StackSplitFrame:Hide() end
		if IsControlKeyDown() and DressUpFrame and DressUpFrame:IsShown() and not InCombatLockdown() then
			HideUIPanel(DressUpFrame)
		end
	end)
end

local function build()
	frame = CreateFrame("Frame", "AskClaudeFrame", UIParent, "BackdropTemplate")
	frame:SetSize(460, 420)
	local p = AskClaudeDB.pos
	if p then frame:SetPoint(p[1], UIParent, p[2], p[3], p[4]) else frame:SetPoint("CENTER") end
	frame:SetFrameStrata("HIGH")
	frame:SetClampedToScreen(true)
	frame:SetBackdrop({
		bgFile = "Interface\\Tooltips\\UI-Tooltip-Background",
		edgeFile = "Interface\\Tooltips\\UI-Tooltip-Border",
		edgeSize = 14, insets = {left = 3, right = 3, top = 3, bottom = 3},
	})
	frame:SetBackdropColor(0.05, 0.05, 0.07, 0.95)
	frame:SetMovable(true)
	frame:EnableMouse(true)
	frame:RegisterForDrag("LeftButton")
	frame:SetScript("OnDragStart", frame.StartMoving)
	frame:SetScript("OnDragStop", function(self)
		self:StopMovingOrSizing()
		local a, _, b, x, y = self:GetPoint()
		AskClaudeDB.pos = {a, b, x, y}
	end)
	tinsert(UISpecialFrames, "AskClaudeFrame")

	local title = frame:CreateFontString(nil, "OVERLAY", "GameFontNormal")
	title:SetPoint("TOPLEFT", 12, -11)
	title:SetText("Ask Claude")
	CreateFrame("Button", nil, frame, "UIPanelCloseButton"):SetPoint("TOPRIGHT", -2, -2)

	local check = CreateFrame("CheckButton", nil, frame, "UICheckButtonTemplate")
	check:SetSize(22, 22)
	check:SetPoint("TOPRIGHT", -150, -6)
	check:SetChecked(AskClaudeDB.storage and true or false)
	check:SetScript("OnClick", function(self) AskClaudeDB.storage = self:GetChecked() and true or false end)
	local label = frame:CreateFontString(nil, "OVERLAY", "GameFontHighlightSmall")
	label:SetPoint("LEFT", check, "RIGHT", 2, 0)
	label:SetText("Send bags and bank")

	log = CreateFrame("ScrollingMessageFrame", nil, frame)
	log:SetPoint("TOPLEFT", 12, -34)
	log:SetPoint("BOTTOMRIGHT", -12, 132)
	log:SetFontObject(ChatFontNormal)
	log:SetJustifyH("LEFT")
	log:SetFading(false)
	log:SetMaxLines(1000)
	log:SetHyperlinksEnabled(true)
	log:SetScript("OnHyperlinkClick", function(_, link, text, button) SetItemRef(link, text, button) end)
	log:EnableMouseWheel(true)
	log:SetScript("OnMouseWheel", function(self, delta)
		for _ = 1, 3 do if delta > 0 then self:ScrollUp() else self:ScrollDown() end end
	end)

	status = frame:CreateFontString(nil, "OVERLAY", "GameFontHighlightSmall")
	status:SetPoint("BOTTOMLEFT", 14, 16)
	status:SetPoint("BOTTOMRIGHT", -120, 16)
	status:SetJustifyH("LEFT")

	local holder = CreateFrame("Frame", nil, frame, "BackdropTemplate")
	holder:SetPoint("BOTTOMLEFT", 10, 44)
	holder:SetPoint("BOTTOMRIGHT", -10, 44)
	holder:SetHeight(80)
	holder:SetBackdrop({bgFile = "Interface\\ChatFrame\\ChatFrameBackground"})
	holder:SetBackdropColor(0, 0, 0, 0.6)
	holder:EnableMouse(true)

	scroll = CreateFrame("ScrollFrame", nil, holder)
	scroll:SetPoint("TOPLEFT", 6, -6)
	scroll:SetPoint("BOTTOMRIGHT", -6, 6)
	box = CreateFrame("EditBox", nil, scroll)
	box:SetMultiLine(true)
	box:SetAutoFocus(false)
	box:SetFontObject(ChatFontNormal)
	box:SetWidth(424)
	box:SetMaxBytes(0)
	box:SetMaxLetters(0)
	scroll:SetScrollChild(box)
	holder:SetScript("OnMouseDown", function() box:SetFocus() end)

	box:SetScript("OnCursorChanged", function(_, _, y, _, height)
		local top, view = scroll:GetVerticalScroll(), scroll:GetHeight()
		if -y < top then
			scroll:SetVerticalScroll(math.max(0, -y))
		elseif -y + height > top + view then
			scroll:SetVerticalScroll(-y + height - view)
		end
	end)
	box:SetScript("OnEnterPressed", function(self)
		if IsShiftKeyDown() then self:Insert("\n") else send() end
	end)
	box:SetScript("OnEscapePressed", function(self)
		if state == "copy" then toAsk() end
		self:ClearFocus()
	end)
	box:SetScript("OnTextChanged", function(self, userInput)
		if not userInput then return end
		if readReply(self:GetText()) then return end
		if state == "copy" then selectPayload() end -- keep the block intact
	end)
	box:SetScript("OnKeyDown", function(_, key)
		if key == "C" and IsControlKeyDown() and state == "copy" then
			local sent = payload
			C_Timer.After(0.2, function() -- let the game finish copying first
				if state == "copy" and payload == sent then
					toAsk("Copied. When you hear the chime, click here and press Ctrl+V.")
					box:ClearFocus()
				end
			end)
		end
	end)

	sendButton = CreateFrame("Button", nil, frame, "UIPanelButtonTemplate")
	sendButton:SetSize(100, 24)
	sendButton:SetPoint("BOTTOMRIGHT", -10, 10)
	sendButton:SetScript("OnClick", send)
	toAsk()
end

function AskClaude_Open()
	if not frame then build() end
	frame:Show()
	-- Wait a frame so the hotkey itself isn't typed into the box.
	C_Timer.After(0, function() box:SetFocus() end)
end

function AskClaude_AskHovered()
	if InCombatLockdown() then print("Ask Claude: not while you're in combat.") return end
	local link
	if TooltipUtil and TooltipUtil.GetDisplayedItem then
		local _, l = try(TooltipUtil.GetDisplayedItem, GameTooltip)
		link = l
	end
	if not usable(link) and GameTooltip.GetItem then
		local _, l = try(GameTooltip.GetItem, GameTooltip)
		link = l
	end
	if not (usable(link) and GameTooltip:IsShown()) then
		print("Ask Claude: hover over an item first.")
		return
	end
	local lines = {}
	for i = 2, try(GameTooltip.NumLines, GameTooltip) or 0 do
		local left = _G["GameTooltipTextLeft" .. i]
		local text = left and trim(plain(try(left.GetText, left)))
		if text and text ~= "" then lines[#lines + 1] = text end
	end
	if not frame then build() end
	frame:Show()
	C_Timer.After(0, function()
		toAsk()
		hovered = {id = idOf(link), lines = lines}
		local question = HOVER_QUESTION
		if slotsFor(link) then
			question = #equipmentSets() > 0 and GEAR_QUESTION or WORN_QUESTION
		end
		box:SetText(link .. " " .. question)
		send()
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
