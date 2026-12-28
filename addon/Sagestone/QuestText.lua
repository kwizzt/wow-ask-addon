-- Everything a question says about one quest: how far you are, where it starts and ends, its chain and its rewards.
local _, ns = ...
local usable, plain, oneLine, try, positive, eachOf = ns.usable, ns.plain, ns.oneLine, ns.try, ns.positive, ns.eachOf
local field, isDone, questName, questState, objectivesOf = ns.field, ns.isDone, ns.questName, ns.questState, ns.objectivesOf

---------------------------------------------------------------------------
-- Who and where
---------------------------------------------------------------------------
-- " in Blackrock Depths (40, 51)", or nothing if the zone isn't known.
local function placeOf(zone, spawns)
	local name = positive(zone) and try(C_Map and C_Map.GetAreaInfo, zone)
	if not usable(name) then return "" end
	local at = type(spawns) == "table" and type(spawns[zone]) == "table" and spawns[zone][1]
	local x, y = type(at) == "table" and at[1], type(at) == "table" and at[2]
	return " in " .. plain(name) .. (x and y and x > 0 and string.format(" (%d, %d)", x, y) or "")
end

-- Who starts or ends a quest: {npcs, objects, items} becomes "Mistress Nagmara in Blackrock Depths".
local function whoIs(list)
	if type(list) ~= "table" then return nil end
	local out = {}
	for kind, database in ipairs({"Npc", "Object", "Item"}) do
		eachOf(list[kind], function(id)
			local name = field(database, id, "name")
			if #out < 3 and usable(name) then
				if database == "Item" then
					out[#out + 1] = "the item " .. plain(name)
				else
					out[#out + 1] = plain(name) .. placeOf(field(database, id, "zoneID"), field(database, id, "spawns"))
				end
			end
		end)
	end
	return #out > 0 and table.concat(out, " or ") or nil
end

---------------------------------------------------------------------------
-- The quests around it
---------------------------------------------------------------------------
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
		if best then seen[best] = true end
		return best
	end
	local at = id
	for _ = 1, MAX_CHAIN do
		at = pick(field("Quest", at, "preQuestSingle")) or pick(field("Quest", at, "preQuestGroup"))
		if not at then break end
		table.insert(chain, 1, at)
	end
	at = id
	for _ = 1, MAX_CHAIN do
		at = pick({field("Quest", at, "nextQuestInChain")})
		if not at then break end
		chain[#chain + 1] = at
	end
	if #chain == 1 then return nil end
	local out = {"Quest chain, from Questie's database:"}
	for i, q in ipairs(chain) do
		local level = positive(field("Quest", q, "questLevel"))
		out[#out + 1] = string.format("%d. %s%s, %s%s", i, questName(q) or log[q] or "?", level and ", level " .. level or "",
			ns.STATE_TEXT[questState(q, log)], q == id and " (the linked quest)" or "")
	end
	return table.concat(out, "\n")
end

---------------------------------------------------------------------------
-- How far you are. Each returns the line for the box, and the same in a few words for Claude.
---------------------------------------------------------------------------
local function loggedStatus(id, known)
	local left, total = {}, 0
	for _, o in ipairs(objectivesOf(id)) do
		total = total + 1
		if not o.done then left[#left + 1] = o.text end
	end
	if try(C_QuestLog.ReadyForTurnIn, id) == true or total > 0 and #left == 0 then
		local who = known and whoIs(field("Quest", id, "finishedBy"))
		return "READY TO TURN IN. " .. (who and "Go to " .. who .. "." or "Every part is done."), "in my log, ready to turn in"
	end
	return "IN YOUR LOG. " .. (#left > 0 and "Left: " .. table.concat(left, ", ") or "You haven't finished it yet."),
		"in my log" .. (total > 0 and string.format(", %d of %d parts done", total - #left, total) or "")
end

local function questStatus(id, log)
	local known = usable(field("Quest", id, "name"))
	if log[id] then return loggedStatus(id, known) end
	local state = known and questState(id, log) or isDone(id) and "done" or "unknown"
	if state == "done" then return "ALREADY DONE. You have completed this quest.", "already completed" end
	if state == "unknown" then
		return "UNKNOWN. " .. (ns.hasQuestDB() and "Questie's database doesn't have this quest."
			or "Questie's database isn't loaded, so I can't tell if you can do it."), "not in my log"
	end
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

---------------------------------------------------------------------------
-- Rewards, from your quest log or from the quest giver's window.
---------------------------------------------------------------------------
-- {money = copper, answered = whether the game said anything, {kind = heading, {id, link, name, amount}...}...},
-- or nil when the quest is in neither.
local MAX_REWARDS = 6
local function readRewards(id, logged)
	local rewards = {answered = false}
	local function read(kind, count, info, link)
		local list = {kind = kind}
		rewards.answered = rewards.answered or type(count) == "number"
		for i = 1, math.min(type(count) == "number" and count or 0, MAX_REWARDS) do
			local name, _, amount, _, _, itemID = try(info, i)
			local full = try(link, i)
			itemID = ns.idOf(full) or (type(itemID) == "number" and itemID) or nil
			if itemID then
				list[#list + 1] = {id = itemID, link = usable(full) and full or ("item:" .. itemID), amount = tonumber(amount) or 1,
					name = usable(name) and plain(name) or ("item " .. itemID)}
			end
		end
		if #list > 0 then rewards[#rewards + 1] = list end
	end
	local CHOOSE, ALWAYS = "Choose one of these rewards", "You always get"
	if logged then
		-- The game only answers for the selected quest, so select it for a moment.
		local before = try(C_QuestLog.GetSelectedQuest)
		try(C_QuestLog.SetSelectedQuest, id)
		read(CHOOSE, try(GetNumQuestLogChoices, id, true), function(i) return GetQuestLogChoiceInfo(i, id) end,
			function(i) return GetQuestLogItemLink("choice", i) end)
		read(ALWAYS, try(GetNumQuestLogRewards, id), function(i) return GetQuestLogRewardInfo(i, id) end,
			function(i) return GetQuestLogItemLink("reward", i) end)
		rewards.money = try(GetQuestLogRewardMoney, id)
		if type(before) == "number" and before > 0 then try(C_QuestLog.SetSelectedQuest, before) end
	elseif QuestFrame and QuestFrame:IsShown() and try(GetQuestID) == id then
		read(CHOOSE, try(GetNumQuestChoices), function(i) return GetQuestItemInfo("choice", i) end,
			function(i) return GetQuestItemLink("choice", i) end)
		read(ALWAYS, try(GetNumQuestRewards), function(i) return GetQuestItemInfo("reward", i) end,
			function(i) return GetQuestItemLink("reward", i) end)
		rewards.money = try(GetRewardMoney)
	else
		return nil
	end
	return rewards
end

local function describeRewards(rewards, parts)
	local covered = {}
	for _, list in ipairs(rewards) do
		parts[#parts + 1] = "\n" .. list.kind .. ":"
		for _, item in ipairs(list) do
			local slots = ns.slotsFor(item.link)
			if slots then
				parts[#parts + 1] = "\nReward item (ID " .. item.id .. "):\n" .. ns.tooltipText(item.link)
				ns.compareGear(item.id, slots, parts, covered)
			else
				parts[#parts + 1] = "- " .. item.name .. (item.amount > 1 and " x" .. item.amount or "")
			end
		end
	end
	local money = rewards.money
	if type(money) == "number" and money > 0 then
		parts[#parts + 1] = string.format("\nMoney reward: %dg %ds", math.floor(money / 10000), math.floor(money / 100) % 100)
	elseif #rewards == 0 and rewards.answered then
		parts[#parts + 1] = "\nRewards: no items or money"
	end
end

---------------------------------------------------------------------------
-- All of it
---------------------------------------------------------------------------
-- What to do and the story behind it: from the game if the quest is in your log, else from the database.
local function addGoal(id, logged, add)
	local index = logged and try(C_QuestLog.GetLogIndexForQuestID, id)
	local story, goal
	if index then story, goal = try(GetQuestLogQuestText, index) end
	if usable(goal) then
		add("Goal: " .. oneLine(goal))
	else
		eachOf(field("Quest", id, "objectivesText"), function(text)
			if usable(text) then add("Goal: " .. oneLine(text)) end
		end)
	end
	if usable(story) then add("Quest text: " .. oneLine(story):sub(1, 900)) end
end

-- Where you have the items it asks for.
local MAX_PLACES = 8
local function addPlaces(id, parts)
	local objectives, count = field("Quest", id, "objectives"), 0
	eachOf(type(objectives) == "table" and objectives[3], function(o)
		local place = count < MAX_PLACES and type(o) == "table" and type(o[1]) == "number" and ns.whereIs(o[1])
		if place then
			count = count + 1
			parts[#parts + 1] = place
		end
	end)
end

-- Adds to parts, and returns the line for the box, if there is one.
local function describeQuest(link, parts)
	local id = tonumber(link:match("quest:(%d+)"))
	if not id then parts[#parts + 1] = "\nLinked quest:\n" .. ns.tooltipText(link) return nil end
	local log = ns.readQuestLog()
	local verdict, status = questStatus(id, log)
	local about = {"\nLinked quest (ID " .. id .. "):", log[id] or questName(id) or "Unknown name"}
	local function add(text) about[#about + 1] = text end
	local level, need = positive(field("Quest", id, "questLevel")), positive(field("Quest", id, "requiredLevel"))
	if level then add("Level " .. level .. " quest" .. (need and ", from level " .. need or "")) end
	add("My status: " .. status)
	for _, o in ipairs(log[id] and objectivesOf(id) or {}) do add("Objective: " .. o.text .. (o.done and " (done)" or "")) end
	addGoal(id, log[id], add)
	local from, to = whoIs(field("Quest", id, "startedBy")), whoIs(field("Quest", id, "finishedBy"))
	if from then add("Starts with: " .. from) end
	if to then add("Turn in to: " .. to) end
	local chain = ns.hasQuestDB() and questChain(id, log)
	if chain then add(chain) end
	parts[#parts + 1] = table.concat(about, "\n")
	if SagestoneDB.storage then addPlaces(id, parts) end
	local rewards = readRewards(id, log[id])
	if rewards then describeRewards(rewards, parts) end
	return verdict
end

ns.describeQuest = describeQuest
