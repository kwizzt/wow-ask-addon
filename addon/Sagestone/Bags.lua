-- Bags and banks of all your characters, as your bag addon last saw them.
local _, ns = ...
local usable, plain, try, itemName = ns.usable, ns.plain, ns.try, ns.itemName

local MAX_STORED = 200 -- different items listed for each bag or bank list

-- containers: a list of bags, each a list of slots {itemID, itemCount, itemLink}
local function eachItem(containers, fn)
	for _, bag in pairs(type(containers) == "table" and containers or {}) do
		for _, slot in pairs(type(bag) == "table" and (bag.slots or bag) or {}) do
			local id = type(slot) == "table" and slot.itemID
			if id then fn(id, slot.itemCount or 1, slot.itemLink) end
		end
	end
end

local function myName()
	local name, surname = try(UnitFullName, "player")
	if not usable(name) then return "Unnamed" end
	return plain(name) .. (usable(surname) and " " .. plain(surname) or "")
end

-- What to call another character, after its class and where it is.
local function altName(name, token, otherRealm, otherFaction)
	local class = LOCALIZED_CLASS_NAMES_MALE and LOCALIZED_CLASS_NAMES_MALE[token] or token
	return name .. " (" .. class .. " alt" .. (otherRealm and ", another realm" or otherFaction and ", other faction" or "") .. ")"
end

---------------------------------------------------------------------------
-- Baganator keeps its data in Syndicator. Only its public functions are used.
---------------------------------------------------------------------------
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

---------------------------------------------------------------------------
-- Bagnon keeps its data in BrotherBags[realm][character][bag].items[slot], each one
-- "item ID" or "item link numbers;count". On Forever a "realm" is a ruleset, such as PvE.
---------------------------------------------------------------------------
local function bagnonAddon() return Bagnon or Bagnonium end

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
			local list = (index == -2 or index >= 0 and index <= ns.LAST_BAG) and bags or bank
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

---------------------------------------------------------------------------
-- Without a bag addon: what is on you right now.
---------------------------------------------------------------------------
local function ownBags()
	local bag = {}
	ns.eachBagSlot(function(index, slot)
		local info = try(C_Container.GetContainerItemInfo, index, slot)
		if type(info) == "table" and info.itemID then
			bag[#bag + 1] = {itemID = info.itemID, itemCount = info.stackCount, itemLink = info.hyperlink}
		end
	end)
	return {{name = myName() .. " (this character)", bags = {bag}, live = true}},
		"My bank and other characters are unknown without Baganator or Bagnon."
end

---------------------------------------------------------------------------
-- Which of them to use
---------------------------------------------------------------------------
-- read gives {name = "Anna (this character)" or "Bert (Mage alt)", bags = ..., bank = ...}, this one first,
-- and what is missing, if anything.
local SOURCES = {
	{key = "baganator", name = "Baganator", here = function() return Syndicator and Syndicator.API end, read = syndicatorCharacters},
	{key = "bagnon", name = "Bagnon", here = function() return type(BrotherBags) == "table" and bagnonAddon() ~= nil end, read = bagnonCharacters},
	{key = "game", name = "The game (this character only)", here = function() return true end, read = ownBags},
}

-- The chosen one, if it is loaded, or else the first that is.
local function bagSource(chosen)
	local first
	for _, source in ipairs(SOURCES) do
		if source.here() then
			if source.key == chosen then return source end
			first = first or source
		end
	end
	return first
end

local function characters() return bagSource(SagestoneDB.bags).read() end

-- Bagnon stores numbers only. Asking for the names early means the game has them when you need them.
local function loadBagnonNames()
	if bagSource(SagestoneDB.bags).key ~= "bagnon" then return end
	local ids, seen = {}, {}
	for _, who in ipairs(characters() or {}) do
		for _, place in ipairs({who.bags, who.bank}) do
			eachItem(place, function(id)
				if not seen[id] and not itemName(id) then ids[#ids + 1] = id end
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

---------------------------------------------------------------------------
-- In words
---------------------------------------------------------------------------
local function countItems(containers)
	local counts, names, order = {}, {}, {}
	eachItem(containers, function(id, count, link)
		if not counts[id] then
			local name = usable(link) and plain(link):match("%[([^%]]+)%]")
			counts[id], names[id] = 0, name or itemName(id) or "item " .. id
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
	return "\nWhere I have " .. (itemName(id) or "this item") .. ": " .. (#out > 0 and table.concat(out, ", ") or "nowhere in recorded bags or banks")
end

-- The app looks for the first line of this, to send only the newest copy to Claude.
local function storedText()
	local out = {"\nWhat I have stored (banks as of each character's last visit):"}
	local list, problem = characters()
	for _, who in ipairs(list or {}) do
		out[#out + 1] = "Bags of " .. who.name .. ": " .. countItems(who.bags)
		if who.bank then out[#out + 1] = "Bank of " .. who.name .. ": " .. countItems(who.bank) end
	end
	if problem then out[#out + 1] = "Bags and banks: " .. problem end
	return table.concat(out, "\n")
end

ns.BAG_SOURCES, ns.bagSource, ns.bagnonAddon, ns.loadBagnonNames = SOURCES, bagSource, bagnonAddon, loadBagnonNames
ns.myName, ns.whereIs, ns.storedText = myName, whereIs, storedText
