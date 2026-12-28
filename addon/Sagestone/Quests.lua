-- Your quest log, and which quests use an item (from QuestieDB, which Questie installs).
local _, ns = ...
local usable, plain, try, positive, eachOf = ns.usable, ns.plain, ns.try, ns.positive, ns.eachOf

---------------------------------------------------------------------------
-- The database
---------------------------------------------------------------------------
local questDB -- nil without Questie
local questsByItem, indexReady = {}, false

local function hasQuestDB() return questDB ~= nil end
local function questsRead() return indexReady end

-- kind: Quest, Item, Npc or Object. nil for anything the database doesn't know.
local function field(kind, id, key)
	local part = questDB and questDB[kind]
	return part and try(part.Get, id, key)
end

local function linkQuest(item, quest, how)
	if not positive(item) then return end
	questsByItem[item] = questsByItem[item] or {}
	questsByItem[item][quest] = questsByItem[item][quest] or how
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

-- Reads every quest once.
local function buildQuestIndex()
	if GetLibQuestieDB then questDB = try(GetLibQuestieDB, 6, "Sagestone") else questDB = LibQuestieDB end
	local ids = questDB and questDB.Quest and questDB.Item and try(questDB.Quest.GetAllIds)
	if type(ids) ~= "table" then questDB = nil return end
	ns.overFrames(ids, indexQuest, function() indexReady = true end)
end

---------------------------------------------------------------------------
-- What you can still do
---------------------------------------------------------------------------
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
	local races = questDB and questDB.Enum and questDB.Enum.raceMaskById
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

local function questName(id)
	local name = try(C_QuestLog and C_QuestLog.GetTitleForQuestID, id)
	if not usable(name) then name = field("Quest", id, "name") end
	return usable(name) and plain(name) or nil
end

local function completedIDs()
	local ids = try(C_QuestLog and C_QuestLog.GetAllCompletedQuestIDs)
	if type(ids) ~= "table" or #ids == 0 then return nil end
	table.sort(ids)
	return table.concat(ids, " ", 1, math.min(#ids, 2000))
end

---------------------------------------------------------------------------
-- Your quest log
---------------------------------------------------------------------------
-- {[quest ID] = title}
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

-- The parts of a quest in your log: {{text = "Wolves slain: 3/8", done = false}, ...}
local function objectivesOf(quest)
	local out = {}
	for _, o in ipairs(try(C_QuestLog.GetQuestObjectives, quest) or {}) do
		if usable(o.text) then out[#out + 1] = {text = plain(o.text), done = o.finished} end
	end
	return out
end

-- Your quest log with every objective, read once for as many items as you like.
local function readObjectives()
	local all = {log = readQuestLog()}
	for quest, title in pairs(all.log) do
		for _, o in ipairs(objectivesOf(quest)) do all[#all + 1] = {quest = quest, title = title, text = o.text} end
	end
	return all
end

---------------------------------------------------------------------------
-- Whether a quest still needs an item
---------------------------------------------------------------------------
-- Every quest the database connects to an item: {[quest ID] = how}
local function questsFor(id)
	local found = {}
	if not indexReady then return found end
	for quest, how in pairs(questsByItem[id] or {}) do found[quest] = how end
	eachOf(field("Item", id, "relatedQuests"), function(q) found[q] = found[q] or "is related to it" end)
	local starts = positive(field("Item", id, "startQuest"))
	if starts then found[starts] = found[starts] or "starts from it" end
	return found
end

-- quests: the name of one quest for each state that any of them is in
local function questVerdict(quests, onlyForQuests)
	if quests.log then return "keep", "KEEP. A quest in your log uses it: " .. quests.log .. "." end
	if quests.open then return "keep", "KEEP. You haven't done a quest that uses it: " .. quests.open .. "." end
	if quests["repeat"] then return "repeat", "OPTIONAL. Only a repeatable turn-in still uses it: " .. quests["repeat"] .. "." end
	if next(quests) and onlyForQuests then
		return "done", "PROBABLY SAFE TO DESTROY. Every known quest that uses it is finished or not available to you."
	end
	if next(quests) then
		return "unneeded", "No quest needs it any more, but it isn't a quest-only item, so it may have other uses or be worth selling."
	end
	return "unknown", "UNKNOWN. " .. (not questDB and "Questie's database isn't loaded."
		or not indexReady and "Still reading Questie's database; try again in a few seconds."
		or "Questie's database has no quest for it.")
end

-- word: keep | repeat | done (a quest-only item no quest needs) | unneeded | unknown
-- verdict: the same in a sentence, lines: what explains it, quest: the one to keep it for
local MAX_LISTED = 15
local function questCheck(id, name, classID, objectives)
	objectives = objectives or readObjectives()
	local quests, lines = {}, {}
	-- The quest log itself comes first: it also covers quests the database lacks.
	for _, o in ipairs(objectives) do
		if name ~= "" and o.text:lower():find(name:lower(), 1, true) then
			quests.log = o.title
			lines[#lines + 1] = string.format("- %s (quest %d): %s, in my quest log now", o.title, o.quest, o.text)
		end
	end
	local found, order = questsFor(id), {}
	for quest in pairs(found) do order[#order + 1] = quest end
	table.sort(order)
	for i, quest in ipairs(order) do
		local state, title = questState(quest, objectives.log), field("Quest", quest, "name")
		title = usable(title) and plain(title) or "?"
		quests[state] = quests[state] or title
		if i <= MAX_LISTED then
			lines[#lines + 1] = string.format("- %s (quest %d) %s: %s", title, quest, found[quest], STATE_TEXT[state])
		end
	end
	local word, verdict = questVerdict(quests, classID == 12)
	return {word = word, verdict = verdict, lines = lines, quest = quests.log or quests.open}
end

ns.hasQuestDB, ns.questsRead, ns.field, ns.buildQuestIndex = hasQuestDB, questsRead, field, buildQuestIndex
ns.isDone, ns.questState, ns.STATE_TEXT, ns.questName, ns.completedIDs = isDone, questState, STATE_TEXT, questName, completedIDs
ns.readQuestLog, ns.objectivesOf, ns.readObjectives, ns.questCheck = readQuestLog, objectivesOf, readObjectives, questCheck
