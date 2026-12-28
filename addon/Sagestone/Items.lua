-- What the game knows about items.
local _, ns = ...
local usable, plain, trim, try = ns.usable, ns.plain, ns.trim, ns.try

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

local function idOf(link) return usable(link) and tonumber(link:match("item:(%d+)")) or nil end

local function itemName(id)
	local name = try(C_Item and C_Item.GetItemNameByID, id)
	return usable(name) and plain(name) or nil
end

-- Where it is worn and what class of item it is, which the game always knows.
local function itemKind(link)
	local _, _, _, equipLoc, _, classID = try((C_Item and C_Item.GetItemInfoInstant) or GetItemInfoInstant, link)
	return equipLoc, classID
end

-- The rest, all of it nil until the game has loaded the item. try() gives too few values for this one.
local function itemFacts(item)
	local facts = {pcall(C_Item.GetItemInfo, item)}
	if not facts[1] then return {} end
	return {name = facts[2], link = facts[3], minLevel = facts[6], subType = facts[8], vendor = facts[12], bind = facts[15]}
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

-- The slots a piece of gear goes in, or nil if you can't wear it.
local function slotsFor(link) return SLOTS[itemKind(link) or ""] end

-- Every slot of the bags on you, or up to the last one given. Stops when fn returns something, and returns that.
local LAST_BAG = NUM_TOTAL_EQUIPPED_BAG_SLOTS or 5
local function eachBagSlot(fn, last)
	for bag = 0, last or LAST_BAG do
		for slot = 1, try(C_Container and C_Container.GetContainerNumSlots, bag) or 0 do
			local result = fn(bag, slot)
			if result then return result end
		end
	end
end

ns.tooltipText, ns.idOf, ns.itemName, ns.itemKind, ns.itemFacts = tooltipText, idOf, itemName, itemKind, itemFacts
ns.slotsFor, ns.eachBagSlot, ns.LAST_BAG = slotsFor, eachBagSlot, LAST_BAG
