-- The small box over the game. It shows one page at a time: Typing.lua, Copying.lua and CraftList.lua
-- each add theirs. The conversation itself is in the app's window, over the game.
local _, ns = ...

local frame -- made the first time you need it
local builders, pages = {}, {}

-- build(frame) makes the page and returns it.
local function addPage(build) builders[#builders + 1] = build end

local function showPage(page)
	for _, other in ipairs(pages) do
		if other ~= page then other:Hide() end
	end
	page:Show()
end

local function rememberSpot(self)
	self:StopMovingOrSizing()
	-- The top middle, so every size of the box opens in the same place.
	local x, y = self:GetCenter(), self:GetTop()
	SagestoneDB.spot = {x, y}
	self:ClearAllPoints()
	self:SetPoint("TOP", UIParent, "BOTTOMLEFT", x, y)
end

local function buildBox()
	if frame then return end
	frame = CreateFrame("Frame", "SagestoneFrame", UIParent)
	frame:Hide()
	CreateFrame("Frame", nil, frame, "DialogBorderDarkTemplate"):SetAllPoints()
	local spot = SagestoneDB.spot
	if spot then
		frame:SetPoint("TOP", UIParent, "BOTTOMLEFT", spot[1], spot[2])
	else
		frame:SetPoint("TOP", 0, -170)
	end
	frame:SetFrameStrata("DIALOG")
	frame:SetToplevel(true)
	frame:SetClampedToScreen(true)
	frame:SetMovable(true)
	frame:EnableMouse(true)
	frame:RegisterForDrag("LeftButton")
	frame:SetScript("OnDragStart", frame.StartMoving)
	frame:SetScript("OnDragStop", rememberSpot)
	frame:SetScript("OnShow", function() PlaySound(SOUNDKIT.IG_QUEST_LOG_OPEN) end)
	frame:SetScript("OnHide", function() PlaySound(SOUNDKIT.IG_QUEST_LOG_CLOSE) end)
	tinsert(UISpecialFrames, "SagestoneFrame") -- Esc closes it
	for _, build in ipairs(builders) do pages[#pages + 1] = build(frame) end
end

ns.addPage, ns.showPage, ns.buildBox = addPage, showPage, buildBox
