-- What the addon puts in your bag windows: the cleanup button, and coloured borders on the items.
local _, ns = ...
local try = ns.try

local windows = {} -- window -> how far to its left the list goes

-- Every visible child that passes the test, a few levels deep.
local function childrenOf(parent, test, depth, out)
	out = out or {}
	if depth == 0 then return out end
	for _, child in ipairs({parent:GetChildren()}) do
		if not try(child.IsForbidden, child) and child:IsVisible() then
			if test(child) then out[#out + 1] = child else childrenOf(child, test, depth - 1, out) end
		end
	end
	return out
end

---------------------------------------------------------------------------
-- The button
---------------------------------------------------------------------------
local function overButton(self)
	GameTooltip:SetOwner(self, "ANCHOR_RIGHT")
	GameTooltip:SetText("Clean up bags", 1, 1, 1)
	GameTooltip:AddLine("Shows what to keep, sell, auction or destroy. It never does any of it for you.", nil, nil, nil, true)
	ns.addTipLine(GameTooltip, "Right-click: choose your bag and price addons")
	GameTooltip:Show()
end

local function newButton(parent, size)
	local button = CreateFrame("Button", nil, parent)
	button:SetSize(size, size)
	button:RegisterForClicks("LeftButtonUp", "RightButtonUp")
	button:SetNormalTexture("Interface\\AddOns\\Sagestone\\icon")
	button:SetHighlightTexture("Interface\\Buttons\\ButtonHilight-Square", "ADD")
	button:SetScript("OnEnter", overButton)
	button:SetScript("OnLeave", ns.hideTip)
	button:SetScript("OnClick", function(self, which)
		if which ~= "RightButton" then ns.cleanUp() return end
		if MenuUtil then MenuUtil.CreateContextMenu(self, function(_, root) ns.addSourceChoices(root) end) end
	end)
	return button
end

-- Baganator: left of the row of buttons that ends with Sort, wherever its theme puts that.
local function placeInBaganator(window, button)
	local at = window.SortButton
	if not (at and at:IsVisible()) then at = window.CloseButton end
	if not (at and at:GetLeft()) then return end
	local others = childrenOf(window, function(child) return child ~= button and child:IsObjectType("Button") end, 2)
	for _ = 1, 8 do
		local before
		for _, other in ipairs(others) do
			local right, y = other:GetRight(), select(2, other:GetCenter())
			if other ~= at and right and y and math.abs(right - at:GetLeft()) < 8 and y < at:GetTop() and y > at:GetBottom() and other:GetWidth() < 60 then
				before = other
			end
		end
		if not before then break end
		at = before
	end
	button:ClearAllPoints()
	button:SetPoint("RIGHT", at, "LEFT", -3, 0)
	button:SetFrameLevel(at:GetFrameLevel())
end

local function addToBaganator()
	local skins = Baganator and Baganator.API and Baganator.API.Skins
	if not skins then return end
	local buttons = {}
	local function placeAll()
		C_Timer.After(0, function()
			for window, button in pairs(buttons) do
				if window:IsVisible() then try(placeInBaganator, window, button) end
			end
		end)
	end
	local function found(details)
		local window = type(details) == "table" and details.regionType == "ButtonFrame" and details.region
		if type(window) ~= "table" or buttons[window] then return end
		for _, tag in ipairs(details.tags or {}) do
			if tag == "backpack" then
				buttons[window], windows[window] = newButton(window, 20), 6
				window:HookScript("OnShow", placeAll)
				placeAll()
			end
		end
	end
	for _, details in ipairs(try(skins.GetAllFrames) or {}) do found(details) end
	try(skins.RegisterListener, found)
	local events = Baganator.CallbackRegistry
	if events and events.RegisterCallback then pcall(events.RegisterCallback, events, "ViewComplete", placeAll, "Sagestone") end
end

-- Bagnon builds its row from a list of functions, each returning a button or nothing.
local function addToBagnon()
	local addon = ns.bagnonAddon()
	local list = addon and addon.Inventory and addon.Inventory.MenuButtons
	if type(list) ~= "table" then return end
	local button
	table.insert(list, function(window)
		button = button or newButton(window, 20)
		windows[window] = 46 -- its tabs are on this side
		return button
	end)
end

-- The game's own bags: in the title bar, above their sort button, which also hides it with them.
local function addToGame()
	if not BagItemAutoSortButton then return end
	local button = newButton(BagItemAutoSortButton, 17)
	button:SetPoint("BOTTOMRIGHT", BagItemAutoSortButton, "TOPRIGHT", -18, 13)
	button:SetFrameLevel(520) -- above the title bar
	for _, name in ipairs({"ContainerFrameCombinedBags", "ContainerFrame1", "ContainerFrame2", "ContainerFrame3", "ContainerFrame4", "ContainerFrame5", "ContainerFrame6"}) do
		if _G[name] then windows[_G[name]] = 6 end
	end
end

local function addBagButtons()
	try(addToBaganator)
	try(addToBagnon)
	try(addToGame)
end

-- The open bag window to put the list next to, and how much room to leave on its left.
-- With separate bags open, that is the one furthest to the left.
local function openBagWindow()
	local first
	for window in pairs(windows) do
		if window:IsVisible() and window:GetLeft() and (not first or window:GetLeft() < first:GetLeft()) then first = window end
	end
	return first, windows[first]
end

---------------------------------------------------------------------------
-- The borders
---------------------------------------------------------------------------
local marks = {}

local function newMark()
	local mark = CreateFrame("Frame", nil, UIParent)
	mark.sides = {}
	for i, side in ipairs({{"TOPLEFT", "TOPRIGHT"}, {"BOTTOMLEFT", "BOTTOMRIGHT"}, {"TOPLEFT", "BOTTOMLEFT"}, {"TOPRIGHT", "BOTTOMRIGHT"}}) do
		local line = mark:CreateTexture(nil, "OVERLAY")
		line:SetPoint(side[1])
		line:SetPoint(side[2])
		if i <= 2 then line:SetHeight(3) else line:SetWidth(3) end
		mark.sides[i] = line
	end
	return mark
end

-- The sorted item an item button shows, or nil.
local function itemOn(button, places)
	local bag = try(button.GetBagID, button) or button.bag
	local item = type(bag) == "number" and places[ns.placeOf(bag, button:GetID() or 0)]
	-- Bag addons can show another character in the same window.
	local shown = type(button.BGR) == "table" and button.BGR.itemID or type(button.info) == "table" and button.info.itemID
	if not item or shown and shown ~= item.id or try(button.IsCached, button) then return nil end
	return item
end

-- places: from sortBags, or nil for no borders. pointed: the item that stands out, or nil for all.
local function markItems(places, pointed)
	local used = 0
	for window in pairs(places and windows or {}) do
		local buttons = window:IsVisible() and childrenOf(window, function(child) return child:IsObjectType("ItemButton") end, 9)
		for _, button in ipairs(buttons or {}) do
			local item = itemOn(button, places)
			if item then
				used = used + 1
				marks[used] = marks[used] or newMark()
				local mark, color = marks[used], item.color
				mark:SetParent(button)
				mark:SetAllPoints(button)
				mark:SetFrameLevel(button:GetFrameLevel() + 5)
				for _, line in ipairs(mark.sides) do line:SetColorTexture(color[1], color[2], color[3]) end
				mark:SetAlpha((not pointed or pointed == item) and 1 or 0.15)
				mark:Show()
			end
		end
	end
	for i = used + 1, #marks do marks[i]:Hide() end
end

ns.addBagButtons, ns.openBagWindow, ns.markItems = addBagButtons, openBagWindow, markItems
