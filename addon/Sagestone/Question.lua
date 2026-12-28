-- Turns a question into the block you copy: what you ask, everything it links to, and your character.
local _, ns = ...
local usable, plain, trim, try, idOf, itemName = ns.usable, ns.plain, ns.trim, ns.try, ns.idOf, ns.itemName

local MAX_LINKS = 5

-- What the hover key asks, and how the box puts it in short, since it names the item or quest above that.
local QUESTIONS = {
	bagItem = {ask = "What is this item for, and can I safely destroy or sell it? If it is left over from a quest, use the quest check below.",
		short = "What is this for, and can I get rid of it?"},
	gear = {ask = "Is this an upgrade for any of my equipment sets? Give one verdict for each set heading under the item, with what I'd gain and lose.",
		short = "Is this an upgrade for my sets?"},
	gearWithoutSets = {ask = "Is this an upgrade over what I'm wearing? Say what I'd gain and lose.", short = "Is this an upgrade?"},
	postedItem = {ask = "What is this item, and is it worth getting for me?", short = "What is this, and is it worth getting?"},
	myQuest = {ask = "What do I do next for this quest, and which reward should I pick?", short = "What do I do next, and which reward?"},
	otherQuest = {ask = "What is this quest, and is it worth doing for me?", short = "What is this quest, and is it worth doing?"},
	other = {ask = "What is this, and is it useful to me?"}, -- short already
}

---------------------------------------------------------------------------
-- The block. app/src/protocol.rs reads it, so both sides must agree on this.
---------------------------------------------------------------------------
local function checksum(s)
	local h = 7
	for i = 1, #s do h = (h * 31 + s:byte(i)) % 65521 end
	return string.format("%04x", h)
end

local function newID()
	SagestoneDB.count = ((SagestoneDB.count or 0) + 1) % 1000
	return string.format("%d%03d", time(), SagestoneDB.count)
end

local function newBlock(body)
	body = trim(body)
	return string.format("[[WOWASK:v1:%s:%d:%s]]\n%s\n[[/WOWASK]]", newID(), #body, checksum(body), body)
end

---------------------------------------------------------------------------
-- What goes in it
---------------------------------------------------------------------------
local FINISHED_IDS = "these are the IDs of every quest I have completed: "

-- posted: whether someone posted the item in chat, so it isn't yours. Returns the line for the box, if there is one.
local function describeQuestUse(link, id, posted, parts)
	local _, classID = ns.itemKind(link)
	local check = ns.questCheck(id, itemName(id) or "", classID)
	local verdict = check.verdict
	if posted then
		-- Keeping or destroying it isn't your problem, but a quest of yours wanting it is good to know.
		local wanted = verdict:match("^KEEP%. (.*)")
		if not wanted then return nil end
		verdict = "USEFUL. " .. wanted
	end
	parts[#parts + 1] = "\nQuest check by the addon: " .. verdict
	if #check.lines > 0 then parts[#parts + 1] = table.concat(check.lines, "\n") end
	local ids = check.word == "unknown" and ns.completedIDs()
	if ids then parts[#parts + 1] = "If you find which quest it belongs to, " .. FINISHED_IDS .. ids end
	return verdict
end

-- Lines other addons put on the tooltip you hovered, such as Questie's.
local MAX_NOTES = 12
local function hoverNotes(lines, base, parts)
	local extra = {}
	for _, line in ipairs(lines) do
		if #extra < MAX_NOTES and not base:find(line, 1, true) then extra[#extra + 1] = line end
	end
	if #extra > 0 then parts[#parts + 1] = "Also on the tooltip:\n" .. table.concat(extra, "\n") end
end

local function describeItem(link, about, parts)
	local id, text = idOf(link), ns.tooltipText(link)
	parts[#parts + 1] = "\nLinked item (ID " .. (id or "?") .. "):\n" .. text
	if id and about.id == id then hoverNotes(about.lines, text, parts) end
	if id then parts[#parts + 1] = ns.priceNote(id, link) end
	local slots = ns.slotsFor(link)
	if slots then
		ns.compareGear(id, slots, parts, {})
	elseif id then
		return describeQuestUse(link, id, about.posted, parts)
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
		local link = slot ~= 4 and try(GetInventoryItemLink, "player", slot) -- 4 is the shirt
		if usable(link) then gear[#gear + 1] = plain(link) end
	end
	if #gear > 0 then parts[#parts + 1] = "Equipped gear: " .. table.concat(gear, ", ") end
	for _, set in ipairs(ns.comparedSets()) do
		local names = {}
		for slot = 1, 18 do names[#names + 1] = set.items[slot] and itemName(set.items[slot]) end
		parts[#parts + 1] = "Equipment set \"" .. set.name .. "\": " .. table.concat(names, ", ")
	end
	return table.concat(parts, "\n")
end

-- about: {typed = you wrote it yourself} or, from the hover key, {id = item ID, lines = its tooltip, posted = by someone in chat}
-- Returns the body of the block, and the line for the box if the addon already knows something.
local function buildBody(question, about)
	local parts, verdict = {"Question: " .. trim(plain(question))}, nil
	local seen, count = {}, 0
	for link in question:gmatch("|H.-|h.-|h") do
		local kind, id = link:match("|H(%a+):(%d+)")
		local key = (kind or "?") .. ":" .. (id or "?")
		if kind and not seen[key] and count < MAX_LINKS then
			seen[key], count = true, count + 1
			local target = link:match("|H(.-)|h")
			if kind == "item" then
				verdict = describeItem(target, about, parts) or verdict
				if SagestoneDB.storage and idOf(target) then parts[#parts + 1] = ns.whereIs(idOf(target)) end
			elseif kind == "quest" then
				local status = ns.describeQuest(target, parts)
				verdict = verdict or status
			else
				parts[#parts + 1] = "\nLinked " .. kind .. " (ID " .. id .. "):\n" .. ns.tooltipText(target)
			end
		end
	end
	parts[#parts + 1] = character()
	-- Full lists go only with typed questions. Asking about an item needs just the line above.
	if SagestoneDB.storage and about.typed then parts[#parts + 1] = ns.storedText() end
	return table.concat(parts, "\n"), verdict
end

ns.QUESTIONS, ns.FINISHED_IDS, ns.newBlock, ns.buildBody, ns.character = QUESTIONS, FINISHED_IDS, newBlock, buildBody, character
