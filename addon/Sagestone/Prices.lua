-- Auction prices, as Auctionator or TradeSkillMaster last saw them.
local _, ns = ...
local usable, try, slotsFor, itemFacts = ns.usable, ns.try, ns.slotsFor, ns.itemFacts

-- Each gives the price of one in copper, and how many days old that is if known.
local SOURCES = {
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
local function priceOf(id, link)
	if SagestoneDB.prices == "none" then return end
	local chosen
	for _, source in ipairs(SOURCES) do
		if source.key == SagestoneDB.prices and source.here() then chosen = source end
	end
	for _, source in ipairs(SOURCES) do
		if (not chosen or chosen == source) and source.here() then
			local price, days = source.read(id, link)
			if type(price) == "number" and price > 0 then return price, type(days) == "number" and days or nil, source.name end
		end
	end
end

local function money(copper)
	copper = math.floor(copper + 0.5)
	local gold, silver = math.floor(copper / 10000), math.floor(copper / 100) % 100
	if gold >= 100 or gold > 0 and silver == 0 then return gold .. "g" end
	if gold > 0 then return gold .. "g " .. silver .. "s" end
	if silver > 0 then return silver .. "s" end
	return copper .. "c"
end

local function priceAge(days) return days == 0 and "seen today" or days == 1 and "seen yesterday" or "seen " .. days .. " days ago" end

-- "about 3g each (Auctionator, seen today)"
local function priceWords(price, days, from)
	return "about " .. money(price) .. " each (" .. from .. (days and ", " .. priceAge(days) or "") .. ")"
end

-- One line about what an item sells for, or nil if no addon knows.
local function priceNote(id, link)
	local price, days, from = priceOf(id, link)
	if not price then return nil end
	local vendor = itemFacts(link or id).vendor
	return "Auction house price: " .. priceWords(price, days, from) .. "."
		.. (type(vendor) == "number" and vendor > 0 and " Vendors pay " .. money(vendor) .. " each." or "")
end

ns.PRICE_SOURCES, ns.priceOf, ns.money, ns.priceAge, ns.priceWords, ns.priceNote = SOURCES, priceOf, money, priceAge, priceWords, priceNote
