-- Recipes: what one needs, what you have and what is left to buy, and which items yours use.
local _, ns = ...
local usable, plain, try, priceOf, money = ns.usable, ns.plain, ns.try, ns.priceOf, ns.money

-- Common materials that profession vendors sell without limit, so the auction house is rarely worth it.
local VENDOR = {}
for _, id in ipairs({
	3371, 3372, 8925, 18256, -- vials
	2320, 2321, 4291, 8343, 14341, -- threads
	2324, 2325, 2604, 2605, 4340, 4341, 4342, 6260, 6261, 10290, -- bleach and dyes
	2880, 3466, 3857, -- fluxes and coal
	2678, 2692, 3713, 159, -- spices and water
	4289, 4399, 4400, 4470, 6217, 10647, 10648, -- salt, stocks, wood, rod, ink, parchment
}) do VENDOR[id] = true end

---------------------------------------------------------------------------
-- One recipe
---------------------------------------------------------------------------
-- {name, icon, output = item ID, least, most = made each time, materials = {{id, need}}}, or nil
local function readRecipe(id)
	local schematic = C_TradeSkillUI and try(C_TradeSkillUI.GetRecipeSchematic, id, false)
	if type(schematic) ~= "table" or type(schematic.reagentSlotSchematics) ~= "table" then return nil end
	local basic = Enum and Enum.CraftingReagentType and Enum.CraftingReagentType.Basic or 1
	local materials, byID = {}, {}
	for _, slot in ipairs(schematic.reagentSlotSchematics) do
		local first = (slot.required or slot.reagentType == basic) and type(slot.reagents) == "table" and slot.reagents[1]
		local item, need = first and first.itemID, slot.quantityRequired
		if item and type(need) == "number" and need > 0 then
			if byID[item] then
				byID[item].need = byID[item].need + need
			else
				byID[item] = {id = item, need = need}
				materials[#materials + 1] = byID[item]
			end
		end
	end
	if #materials == 0 then return nil end
	local least = math.max(1, schematic.quantityMin or 1)
	return {name = usable(schematic.name) and plain(schematic.name) or "Recipe", icon = schematic.icon, output = schematic.outputItemID,
		least = least, most = math.max(least, schematic.quantityMax or 1), materials = materials}
end

-- For making this many: how often to craft, and per material what to use from bags and bank and what to buy.
local function planCraft(recipe, amount)
	local crafts, plan, toBuy = math.ceil(amount / recipe.least), {}, 0
	for _, material in ipairs(recipe.materials) do
		local bags = try(C_Item.GetItemCount, material.id) or 0
		local all = math.max(bags, try(C_Item.GetItemCount, material.id, true, false, true, true) or 0)
		local need = material.need * crafts
		local use = math.min(need, all)
		local row = {id = material.id, need = need, use = use, buy = need - use, fromBank = math.max(0, use - bags)}
		if row.buy > 0 then toBuy = toBuy + 1 end
		plan[#plan + 1] = row
	end
	return crafts, plan, toBuy
end

-- What the missing materials cost, next to buying the finished thing. Also puts the cost of each in the plan.
local function craftCost(recipe, amount, plan)
	local cost, known, unknown, vendors, oldest, from = 0, 0, 0, false, nil, nil
	local function use(id)
		local price, days, source = priceOf(id)
		if price then
			from = from or source
			oldest = days and math.max(days, oldest or 0) or oldest
		end
		return price
	end
	for _, row in ipairs(plan) do
		if row.buy > 0 and VENDOR[row.id] then
			vendors = true
		elseif row.buy > 0 then
			local price = use(row.id)
			if price then
				row.cost = price * row.buy
				cost, known = cost + row.cost, known + 1
			else
				unknown = unknown + 1
			end
		end
	end
	local words = {}
	if known > 0 then
		words[1] = "Missing materials: about " .. money(cost) .. (vendors and ", plus what vendors sell" or "")
			.. (unknown > 0 and ", without " .. unknown .. " that " .. (unknown == 1 and "has" or "have") .. " no known price" or "") .. "."
	end
	local each = recipe.output and use(recipe.output)
	if each then
		local whole = each * amount
		words[#words + 1] = "Buying " .. (amount == 1 and "it" or "all " .. amount) .. " finished: about " .. money(whole) .. "."
		if known > 0 and unknown == 0 and math.abs(whole - cost) > whole * 0.05 then
			words[#words + 1] = cost < whole and "Crafting is cheaper." or "Buying is cheaper."
		end
	end
	if #words == 0 then return nil end
	return table.concat(words, " "), "Prices from " .. from .. (oldest and ", the oldest " .. ns.priceAge(oldest) or "") .. "."
end

---------------------------------------------------------------------------
-- All your recipes
---------------------------------------------------------------------------
-- Which items your recipes use, learned whenever you open a profession window:
-- SagestoneDB.recipes[character] = {name = ..., uses = {[item ID] = profession}, seen = {[profession] = true}}
local function myRecipes()
	local key = ns.myName() .. "-" .. tostring(try(GetRealmName) or "")
	SagestoneDB.recipes = SagestoneDB.recipes or {}
	SagestoneDB.recipes[key] = SagestoneDB.recipes[key] or {name = ns.myName(), uses = {}, seen = {}}
	return SagestoneDB.recipes[key]
end

-- The profession window that is open: its name and recipe IDs, or nil if it isn't one of yours.
local function openProfession()
	local ui = C_TradeSkillUI
	if not ui or try(ui.IsTradeSkillLinked) or try(ui.IsTradeSkillGuild) or try(ui.IsTradeSkillGuildMember) or try(ui.IsNPCCrafting) then return nil end
	local about = try(ui.GetBaseProfessionInfo)
	local name = type(about) == "table" and usable(about.professionName) and plain(about.professionName)
	local ids = try(ui.GetAllRecipeIDs)
	if type(ids) ~= "table" or #ids == 0 then ids = try(ui.GetFilteredRecipeIDs) end
	if not name or type(ids) ~= "table" or #ids == 0 then return nil end
	return name, ids
end

local learning = 0
local function learnRecipes()
	learning = learning + 1
	local mine, turn = myRecipes(), learning
	local function newest() return turn == learning end
	C_Timer.After(0.5, function() -- the game sends this many times in a row
		if not newest() then return end
		local profession, ids = openProfession()
		if not profession then return end
		ns.overFrames(ids, function(id)
			local info = try(C_TradeSkillUI.GetRecipeInfo, id)
			local found = type(info) == "table" and info.learned and readRecipe(id)
			for _, material in ipairs(found and found.materials or {}) do mine.uses[material.id] = profession end
		end, function() mine.seen[profession] = true end, newest)
	end)
end

local function watchProfessions()
	local watcher = CreateFrame("Frame")
	watcher:RegisterEvent("TRADE_SKILL_LIST_UPDATE")
	watcher:SetScript("OnEvent", learnRecipes)
end

-- Your professions: {name = crafts}, where crafts is false for the ones that only gather.
local GATHERING = {[182] = true, [393] = true, [356] = true} -- herbalism, skinning, fishing
local function myProfessions()
	local out = {}
	local indexes = {try(GetProfessions)}
	for i = 1, 6 do
		local result = indexes[i] and {pcall(GetProfessionInfo, indexes[i])}
		if result and result[1] and usable(result[2]) then out[plain(result[2])] = not GATHERING[result[8] or 0] end
	end
	return out
end

ns.VENDOR, ns.readRecipe, ns.planCraft, ns.craftCost = VENDOR, readRecipe, planCraft, craftCost
ns.myRecipes, ns.watchProfessions, ns.myProfessions = myRecipes, watchProfessions, myProfessions
