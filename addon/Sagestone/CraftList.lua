-- The page for a recipe: how many you are making, and what to buy for it.
local _, ns = ...
local usable, plain, try, paint, newText, itemLook = ns.usable, ns.plain, ns.try, ns.paint, ns.newText, ns.itemLook
local GOLD, WHITE, SOFT, GREEN, YELLOW, BOOK = ns.GOLD, ns.WHITE, ns.SOFT, ns.GREEN, ns.YELLOW, ns.BOOK

local WIDTH = 440
local FOOT = "Press Enter to walk around with this open. At the auction house, Shift+click a material to put it in the search box."

local frame, page, heading, count, summary, foot
local rows = {}
local recipe -- the one on show, from readRecipe
local requested = {} -- items of that recipe the game was asked to load

---------------------------------------------------------------------------
-- The list
---------------------------------------------------------------------------
local function newMaterialRow()
	local row = ns.newRow(page, WIDTH - 32, 34)
	row.icon = ns.newIcon(row, 26, "LEFT", 2, 0)
	row.name = newText(row, "GameFontHighlight", WHITE, WIDTH - 32 - 36 - 190)
	row.name:SetMaxLines(1)
	row.note = newText(row, "GameFontHighlightSmall", SOFT, WIDTH - 32 - 36 - 190)
	row.note:SetMaxLines(1)
	row.note:SetPoint("LEFT", row.icon, "RIGHT", 8, -8)
	for key, right in pairs({need = 132, use = 68, buy = 4}) do
		row[key] = newText(row, "GameFontHighlight", WHITE, 60)
		row[key]:SetJustifyH("RIGHT")
		row[key]:SetPoint("RIGHT", -right, 0)
	end
	row:SetScript("OnEnter", function(self)
		GameTooltip:SetOwner(self, "ANCHOR_RIGHT")
		if pcall(GameTooltip.SetHyperlink, GameTooltip, "item:" .. self.item) then GameTooltip:Show() end
	end)
	row:SetScript("OnLeave", ns.hideTip)
	-- With the auction house open, the game puts a Shift+clicked item in its search box.
	row:SetScript("OnClick", function(self)
		if self.link and HandleModifiedItemClick then HandleModifiedItemClick(self.link) end
	end)
	return row
end

-- The small line under a material: "7 from your bank; about 39g to buy".
local function materialNote(material, bind)
	local notes = {}
	if material.fromBank > 0 then notes[1] = material.fromBank .. " from your bank" end
	if material.cost then notes[#notes + 1] = "about " .. ns.money(material.cost) .. " to buy" end
	if material.buy > 0 then
		if ns.VENDOR[material.id] then
			notes[#notes + 1] = "vendors sell it"
		elseif bind == 1 or bind == 4 then -- binds when picked up, or a quest item
			notes[#notes + 1] = "soulbound, can't be bought"
		end
	end
	local note = table.concat(notes, "; ")
	return note:sub(1, 1):upper() .. note:sub(2)
end

-- material: a row of the plan from planCraft
local function fillRow(row, material)
	local facts = ns.itemFacts(material.id)
	if not usable(facts.name) and not requested[material.id] then
		requested[material.id] = true -- once, or a failed answer would start it again
		try(C_Item.RequestLoadItemDataByID, material.id)
	end
	local icon, color = itemLook("item:" .. material.id)
	row.link = usable(facts.link) and facts.link or nil
	row.item = material.id
	row.icon:SetTexture(icon)
	row.name:SetText(usable(facts.name) and plain(facts.name) or "Loading...")
	paint(row.name, color)
	row.need:SetText(material.need)
	row.use:SetText(material.use)
	row.buy:SetText(material.buy)
	paint(row.buy, material.buy > 0 and YELLOW or GREEN)
	local note = materialNote(material, facts.bind)
	row.note:SetText(note)
	row.name:ClearAllPoints()
	row.name:SetPoint("LEFT", row.icon, "RIGHT", 8, note ~= "" and 7 or 0)
end

local function showSummary(amount, crafts, plan, toBuy)
	if amount < 1 then
		summary:SetText("Type how many you want to make.")
		paint(summary, SOFT)
		return
	end
	local text = toBuy == 0 and "You have everything." or "Buy " .. toBuy .. (toBuy == 1 and " material." or " different materials.")
	if recipe.most > 1 then
		local each = recipe.least == recipe.most and recipe.least or recipe.least .. " to " .. recipe.most
		text = text .. " Each craft makes " .. each .. ", so craft " .. crafts .. (crafts == 1 and " time." or " times.")
	end
	local cost, source = ns.craftCost(recipe, amount, plan)
	summary:SetText(text .. (cost and "\n" .. cost or ""))
	paint(summary, toBuy == 0 and GREEN or YELLOW)
	foot:SetText((source and source .. " " or "") .. FOOT)
end

local function refresh()
	if not (recipe and page:IsVisible()) then return end
	local amount = count:GetNumber()
	local crafts, plan, toBuy = ns.planCraft(recipe, amount)
	showSummary(amount, crafts, plan, toBuy)
	local y = 68 + summary:GetStringHeight() + 34
	for i, material in ipairs(plan) do
		rows[i] = rows[i] or newMaterialRow()
		local row = rows[i]
		fillRow(row, material)
		row:ClearAllPoints()
		row:SetPoint("TOPLEFT", 16, -y)
		row:Show()
		y = y + row:GetHeight()
	end
	for i = #plan + 1, #rows do rows[i]:Hide() end
	foot:ClearAllPoints()
	foot:SetPoint("TOPLEFT", 18, -y - 8)
	frame:SetSize(WIDTH, y + 8 + foot:GetStringHeight() + 16)
end

---------------------------------------------------------------------------
-- Showing it
---------------------------------------------------------------------------
-- The game can give 0 for a recipe's own icon, which draws nothing.
local function usableIcon(icon) return icon ~= 0 and icon or nil end

local function showRecipe(found)
	recipe, requested = found, {}
	local icon, color = nil, GOLD
	if recipe.output then icon, color = itemLook("item:" .. recipe.output) end
	heading.show(icon ~= BOOK and usableIcon(icon) or usableIcon(recipe.icon) or BOOK, color, recipe.name)
	ns.dropBlock()
	ns.showPage(page)
	frame:Show()
	count:SetText("1")
	refresh()
	-- Wait a frame so the key itself isn't typed into the box.
	C_Timer.After(0, function()
		if not page:IsVisible() then return end
		count:SetFocus()
		count:HighlightText()
	end)
end

-- Returns whether there is such a recipe.
local function openRecipe(id)
	local found = id and ns.readRecipe(id)
	if not found then return false end
	if ns.refuseInCombat() then return true end
	ns.buildBox()
	showRecipe(found)
	return true
end

---------------------------------------------------------------------------
-- Building it
---------------------------------------------------------------------------
local function buildCount()
	count = CreateFrame("EditBox", nil, page, "InputBoxTemplate")
	count:SetSize(54, 24)
	count:SetPoint("TOPRIGHT", -20, -24)
	count:SetAutoFocus(false)
	count:SetNumeric(true)
	count:SetMaxLetters(4)
	count:SetJustifyH("CENTER")
	count:SetScript("OnTextChanged", refresh)
	count:SetScript("OnEnterPressed", function(self) self:ClearFocus() end)
	count:SetScript("OnEscapePressed", function() frame:Hide() end)
end

ns.addPage(function(parent)
	frame = parent
	page = CreateFrame("Frame", nil, frame)
	page:SetAllPoints()
	page:Hide()
	heading = ns.newHeading(page, WIDTH - 68 - 90)
	heading.name:SetMaxLines(1)
	local question = newText(page, "GameFontHighlight", SOFT)
	question:SetPoint("TOPLEFT", heading.name, "BOTTOMLEFT", 0, -5)
	question:SetText("How many are you making?")
	buildCount()
	summary = newText(page, "GameFontNormal", WHITE, WIDTH - 36)
	summary:SetPoint("TOPLEFT", 18, -66)
	for key, right in pairs({["Need"] = 132, ["Use yours"] = 68, ["Buy (AH)"] = 4}) do
		local head = newText(page, "GameFontNormalSmall", GOLD, 62)
		head:SetJustifyH("RIGHT")
		head:SetPoint("TOPRIGHT", summary, "BOTTOMRIGHT", 2 - right, -14)
		head:SetText(key)
	end
	foot = newText(page, "GameFontDisableSmall", nil, WIDTH - 36)
	foot:SetText(FOOT)

	-- Counts follow your bags while the list is open.
	page:RegisterEvent("BAG_UPDATE_DELAYED")
	page:RegisterEvent("ITEM_DATA_LOAD_RESULT")
	page:SetScript("OnEvent", refresh)
	return page
end)

ns.openRecipe = openRecipe
