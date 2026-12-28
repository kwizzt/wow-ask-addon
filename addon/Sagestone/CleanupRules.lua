-- Bag cleanup: decides what to keep, sell, auction or destroy, and why. CleanupList.lua shows it.
local _, ns = ...
local usable, plain, try, slotsFor, money, isDone = ns.usable, ns.plain, ns.try, ns.slotsFor, ns.money, ns.isDone

-- In the order they are listed. frees: whether it would empty bag slots
local GROUPS = {
	{key = "keep", name = "Keep", color = {0.88, 0.73, 0.23}},
	{key = "sell", name = "Sell to a vendor", color = {0.62, 0.62, 0.62}, frees = true},
	{key = "auction", name = "Try the auction house", color = {0.29, 0.61, 0.88}, frees = true},
	{key = "destroy", name = "Safe to destroy", color = {0.90, 0.33, 0.31}, frees = true},
	{key = "ask", name = "Not sure", color = ns.TEAL},
}

-- Hearthstone and tools you'd have to buy or make again.
local TOOLS = {}
for _, id in ipairs({
	6948, 2901, 5956, 7005, 6219, 10498, 4471, 9149, 15846, 7148, -- hearthstone, pick, hammer, knife, spanners, flint, stone, shaker, cables
	6218, 6339, 11130, 11145, 16207, 6256, 6365, 6366, 6367, 19022, 19970, -- enchanting rods and fishing poles
}) do TOOLS[id] = true end

---------------------------------------------------------------------------
-- The rules. Each returns the group, and why in a few words.
-- item: see readBags, you: see aboutYou
---------------------------------------------------------------------------
local function levelOf(link) return tonumber((try(C_Item.GetDetailedItemLevelInfo, link))) end

-- What a piece of gear has to beat: {{name, level}...}, or nil and why that can't be said.
local function rivalsFor(slots, you)
	local rivals = {}
	for _, set in ipairs(you.sets) do
		local any = false
		for _, slot in ipairs(slots) do
			local current = set.items[slot]
			if current then
				any = true
				rivals[#rivals + 1] = {name = "your " .. set.name .. " set", level = levelOf((ns.ownedLink(current)))}
			end
		end
		if not any then return nil, "Your " .. set.name .. " set has nothing there" end
	end
	if #you.sets == 0 then
		for _, slot in ipairs(slots) do
			local worn = try(GetInventoryItemLink, "player", slot)
			if usable(worn) then rivals[#rivals + 1] = {name = "what you're wearing", level = levelOf(worn)} end
		end
		if #rivals == 0 then return nil, "You wear nothing there" end
	end
	return rivals
end

-- Gear that isn't in a set, by item level only. Anything close is left for Claude.
local CLOSE = 5
local function judgeGear(item, you)
	local level = levelOf(item.link)
	if item.quality >= 4 then return "ask", "Epic, worth a second look" end
	if (item.minLevel or 0) > you.level then return "ask", "You can use it at level " .. item.minLevel end
	if item.loc == "INVTYPE_TRINKET" or item.loc == "INVTYPE_RELIC" or not level then return "ask", "Item level doesn't say enough" end
	local rivals, problem = rivalsFor(slotsFor(item.link), you)
	if not rivals then return "ask", problem end
	for _, rival in ipairs(rivals) do
		if not rival.level then return "ask", "Can't compare it with " .. rival.name end
		if level + CLOSE >= rival.level then return "ask", "Might beat " .. rival.name end
	end
	local why = #you.sets > 0 and "Weaker than your sets" or "Weaker than what you're wearing"
	if item.quality >= 2 and not item.bound then return "auction", why end
	if item.quality == 3 then return "ask", "Rare, but weaker than your sets" end
	if not item.worth then return "ask", why .. ", but vendors don't buy it" end
	return "sell", why
end

local function judgeMaterial(item, you)
	local mine = you.recipes.uses[item.id]
	if mine then return "keep", "Your " .. mine .. " uses it" end
	for _, other in pairs(SagestoneDB.recipes) do
		if other ~= you.recipes and other.uses[item.id] then return "keep", plain(other.name) .. "'s " .. other.uses[item.id] .. " uses it" end
	end
	for name, crafts in pairs(you.professions) do
		if crafts and not you.recipes.seen[name] then return "ask", "Open " .. name .. " once so I know what it uses" end
	end
	if item.bound then return "ask", "A material you can't trade" end
	if ns.VENDOR[item.id] and item.worth then return "sell", "None of your recipes use it" end
	return "auction", "None of your recipes use it"
end

local OUTGROWN = 20 -- levels
local function judgeConsumable(item, you)
	local outgrown = (item.minLevel or 0) > 1 and item.minLevel + OUTGROWN <= you.level
	if not outgrown then return "keep", "You can use it" end
	if item.worth then return "sell", "For level " .. item.minLevel .. ", you've outgrown it" end
	return "ask", "For level " .. item.minLevel .. ", but vendors don't buy it"
end

local function judgeRecipe(item, you)
	local known = ns.tooltipText(item.link):find(ITEM_SPELL_KNOWN or "Already known", 1, true)
	if not known and you.professions[item.subType or ""] ~= nil then return "keep", "You could still learn it" end
	local why = known and "You already know it" or "Not for your professions"
	if not item.bound then return "auction", why end
	return known and item.worth and "sell" or "ask", why
end

-- quests: what questCheck says about it
local function judgeQuestItem(item, you, quests)
	if quests.word == "done" then return item.worth and "sell" or "destroy", "Every quest for it is finished or closed to you" end
	if quests.word == "repeat" then return "ask", "Only a repeatable turn-in uses it" end
	return "ask", you.questsRead and "A quest item Questie doesn't know" or "Can't check its quest right now"
end

local function startsNewQuest(item, you)
	return item.starts and not isDone(item.starts)
		and (not ns.hasQuestDB() or ns.questState(item.starts, you.objectives.log) == "open")
end

-- The game's item classes
local CONSUMABLE, CONTAINER, REAGENT, MATERIAL, RECIPE, QUEST, KEY = 0, 1, 5, 7, 9, 12, 13

local function judge(item, you)
	if TOOLS[item.id] then return "keep", "A tool you still need" end
	if you.inSet[item.id] then return "keep", "In your " .. you.inSet[item.id] .. " set" end
	if item.opens then return "keep", "Open it first, there's something inside" end
	if startsNewQuest(item, you) then return "keep", "Starts a quest you haven't done" end
	local quests = ns.questCheck(item.id, item.name, item.class, you.objectives)
	if quests.word == "keep" then return "keep", "For " .. quests.quest end
	if item.class == QUEST then return judgeQuestItem(item, you, quests) end
	if item.class == KEY then return "keep", "A key" end
	if item.quality == 0 then
		if item.worth then return "sell", "Gray, no other use" end
		return "ask", "Gray, but vendors don't buy it"
	end
	if slotsFor(item.link) then return judgeGear(item, you) end
	if item.class == CONSUMABLE then return judgeConsumable(item, you) end
	if item.class == MATERIAL or item.class == REAGENT and you.recipes.uses[item.id] then return judgeMaterial(item, you) end
	if item.class == RECIPE then return judgeRecipe(item, you) end
	return "ask", item.class == CONTAINER and "A spare bag" or "I can't tell what it's for"
end

-- What it is worth, which can change where it goes: the auction house keeps 5% and takes effort.
local GAIN = 5000 -- for less than 50 silver in all, a vendor is easier
local function weigh(item)
	if item.group ~= "sell" and item.group ~= "auction" then return end
	local tradable = item.group == "auction" or not item.bound and item.bind ~= 1 and item.bind ~= 4
	local price, days, from
	if tradable then price, days, from = ns.priceOf(item.id, item.link) end
	local vendor = item.worth and item.vendor or 0
	if price then
		item.price = "Auction house: " .. ns.priceWords(price, days, from)
		local left = price * 0.95
		local gain = (left - vendor) * item.count
		if item.group == "auction" and vendor > 0 and gain < GAIN and left < vendor * 2 then
			item.group, item.why = "sell", "Vendors pay about as much"
		elseif item.group == "sell" and gain >= GAIN and left >= vendor * 2 then
			item.group, item.why = "auction", item.why .. ", but worth more here"
		end
	end
	local each = item.group == "sell" and vendor or price
	item.total = each and each > 0 and each * item.count or nil
end

---------------------------------------------------------------------------
-- Everything in your bags
---------------------------------------------------------------------------
-- What the rules need to know about you, read once for all items.
local function aboutYou()
	local you = {
		level = try(UnitLevel, "player") or 1, sets = ns.comparedSets(), inSet = {}, objectives = ns.readObjectives(),
		professions = ns.myProfessions(), recipes = ns.myRecipes(), questsRead = ns.questsRead(),
	}
	for _, set in ipairs(ns.equipmentSets()) do
		for _, id in pairs(set.items) do you.inSet[id] = you.inSet[id] or set.name end
	end
	return you
end

-- One number for each bag slot
local function placeOf(bag, slot) return bag * 1000 + slot end

local function newItem(bag, slot, info)
	local link, facts = info.hyperlink, ns.itemFacts(info.hyperlink)
	local loc, class = ns.itemKind(link)
	local quest = try(C_Container.GetContainerItemQuestInfo, bag, slot)
	return {
		id = info.itemID, link = link, bag = bag, slot = slot, count = 0, stacks = 0, icon = info.iconFileID,
		name = usable(info.itemName) and plain(info.itemName) or plain(link):match("%[(.-)%]") or "?",
		quality = info.quality or 1, bound = info.isBound, opens = info.hasLoot,
		worth = not info.hasNoValue and facts.vendor ~= 0, minLevel = facts.minLevel, subType = facts.subType, loc = loc, class = class,
		starts = type(quest) == "table" and quest.questID or nil, vendor = facts.vendor, bind = facts.bind,
	}
end

-- Returns a list with one item for all its stacks, and the item in each place.
local function readBags()
	local items, places, byLink = {}, {}, {}
	ns.eachBagSlot(function(bag, slot)
		local info = try(C_Container.GetContainerItemInfo, bag, slot)
		local link = type(info) == "table" and info.hyperlink
		if not (usable(link) and info.itemID) then return end
		local item = byLink[link]
		if not item then
			item = newItem(bag, slot, info)
			byLink[link] = item
			items[#items + 1] = item
		end
		item.count, item.stacks = item.count + (info.stackCount or 1), item.stacks + 1
		places[placeOf(bag, slot)] = item
	end)
	return items, places
end

-- {groups = {keep = {item...}, ...}, free = slots you'd get back, places = {[place] = item}, questsRead = ...}
-- Each item gets its group with its colour, why, and what it is worth: price in words and total in copper.
local function sortBags()
	local you = aboutYou()
	local items, places = readBags()
	local sorted = {groups = {}, free = 0, places = places, questsRead = you.questsRead}
	for _, group in ipairs(GROUPS) do sorted.groups[group.key] = {} end
	for _, item in ipairs(items) do
		item.group, item.why = judge(item, you)
		weigh(item)
		table.insert(sorted.groups[item.group], item)
	end
	for _, group in ipairs(GROUPS) do
		local list = sorted.groups[group.key]
		table.sort(list, function(a, b) return a.name < b.name or a.name == b.name and a.link < b.link end)
		for _, item in ipairs(list) do
			item.color = group.color
			if group.frees then sorted.free = sorted.free + item.stacks end
		end
	end
	return sorted
end

ns.GROUPS, ns.sortBags, ns.placeOf = GROUPS, sortBags, placeOf
