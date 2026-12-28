-- The game's own equipment sets, and what you wear, to compare gear with.
local _, ns = ...
local usable, plain, try, idOf, tooltipText = ns.usable, ns.plain, ns.try, ns.idOf, ns.tooltipText

-- {name = ..., items = {[slot] = itemID}}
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
	local found = ns.eachBagSlot(function(bag, slot)
		local link = try(C_Container.GetContainerItemLink, bag, slot)
		return idOf(link) == id and link
	end, 5) -- at the bank, 5 can be the first bag there
	return found or "item:" .. id, found ~= nil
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

ns.equipmentSets, ns.isCompared, ns.comparedSets, ns.ownedLink, ns.compareGear = equipmentSets, isCompared, comparedSets, ownedLink, compareGear
