-- The menu entries where you choose which addons bags and prices come from.
local _, ns = ...

-- setting: the name in SagestoneDB, where nothing means automatic.
local function addChoice(root, setting, text, value)
	return root:CreateRadio(text, function() return SagestoneDB[setting] == value end, function() SagestoneDB[setting] = value end)
end

local function addSources(root, setting, sources, automatic)
	addChoice(root, setting, "Automatic: " .. automatic, nil)
	for _, source in ipairs(sources) do
		local here = source.here() and true or false
		addChoice(root, setting, source.name .. (here and "" or " (not loaded)"), source.key):SetEnabled(here)
	end
end

local function addSourceChoices(root)
	root:CreateTitle("Bags and banks from")
	addSources(root, "bags", ns.BAG_SOURCES, ns.bagSource(nil).name)
	root:CreateDivider()
	root:CreateTitle("Auction prices from")
	local names = {}
	for _, source in ipairs(ns.PRICE_SOURCES) do if source.here() then names[#names + 1] = source.name end end
	addSources(root, "prices", ns.PRICE_SOURCES, names[1] and table.concat(names, ", then ") or "none loaded")
	addChoice(root, "prices", "Don't use prices", "none")
end

ns.addSourceChoices = addSourceChoices
