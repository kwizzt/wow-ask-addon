-- Colours and small pieces that the box and the cleanup list share, from the game's own templates.
local _, ns = ...
local try, idOf = ns.try, ns.idOf

local GOLD, WHITE, SOFT = {1, 0.82, 0}, {1, 1, 1}, {0.75, 0.72, 0.65}
local GREEN, YELLOW, TEAL = {0.25, 1, 0.25}, {1, 0.9, 0.3}, {0.56, 0.85, 0.79}
local BOOK = "Interface\\Icons\\INV_Misc_Book_09"

local function complain(text) UIErrorsFrame:AddMessage(text, 1, 0.1, 0.1) end

-- Whether you are in combat, and says so.
local function refuseInCombat()
	if not InCombatLockdown() then return false end
	complain("Sagestone can't be used in combat.")
	return true
end

---------------------------------------------------------------------------
-- Text and tooltips
---------------------------------------------------------------------------
local function paint(text, color) text:SetTextColor(color[1], color[2], color[3]) end

local function newText(parent, font, color, width)
	local text = parent:CreateFontString(nil, "OVERLAY", font)
	text:SetJustifyH("LEFT")
	if width then text:SetWidth(width) end
	if color then paint(text, color) end
	return text
end

-- A line of ours on a tooltip. wrap: over more lines if it is long.
local function addTipLine(tooltip, text, wrap) tooltip:AddLine(text, TEAL[1], TEAL[2], TEAL[3], wrap) end

local function hideTip() GameTooltip:Hide() end

---------------------------------------------------------------------------
-- Items
---------------------------------------------------------------------------
-- An item's icon and the colour of its quality.
local function itemLook(link)
	local id = idOf(link)
	local icon = id and try(C_Item and C_Item.GetItemIconByID, id)
	local quality = try(C_Item and C_Item.GetItemQualityByID, link)
	local color = quality and ITEM_QUALITY_COLORS and ITEM_QUALITY_COLORS[quality]
	return icon or BOOK, color and {color.r, color.g, color.b} or WHITE
end

local function newIcon(parent, size, point, x, y)
	local icon = parent:CreateTexture(nil, "ARTWORK")
	icon:SetPoint(point, x, y)
	icon:SetSize(size, size)
	icon:SetTexCoord(0.07, 0.93, 0.07, 0.93) -- without the border that is part of the picture
	return icon
end

-- The top of a page of the box: a big icon with a coloured edge, and a name next to it.
local function newHeading(page, width)
	local icon = newIcon(page, 38, "TOPLEFT", 18, -16)
	local edge = page:CreateTexture(nil, "OVERLAY")
	edge:SetPoint("TOPLEFT", icon, -1, 1)
	edge:SetPoint("BOTTOMRIGHT", icon, 1, -1)
	edge:SetTexture("Interface\\Common\\WhiteIconFrame")
	local name = newText(page, "GameFontNormalMed2", WHITE, width)
	name:SetPoint("TOPLEFT", 68, -17)
	local function show(texture, color, text)
		icon:SetTexture(texture)
		edge:SetVertexColor(color[1], color[2], color[3])
		name:SetText(text)
		paint(name, color)
	end
	return {name = name, show = show}
end

-- A line of a list, which lights up under the mouse.
local function newRow(parent, width, height)
	local row = CreateFrame("Button", nil, parent)
	row:SetSize(width, height)
	row:SetHighlightTexture("Interface\\QuestFrame\\UI-QuestTitleHighlight", "ADD")
	return row
end

---------------------------------------------------------------------------
-- An edit box inside a scroll frame, so long text can't spill out.
---------------------------------------------------------------------------
local function newEditBox(parent, width)
	local area = CreateFrame("ScrollFrame", nil, parent)
	area:SetPoint("TOPLEFT", 10, -9)
	area:SetPoint("BOTTOMRIGHT", -10, 9)
	local edit = CreateFrame("EditBox", nil, area)
	edit:SetMultiLine(true)
	edit:SetAutoFocus(false)
	edit:SetFontObject(ChatFontNormal)
	edit:SetWidth(width)
	edit:SetMaxBytes(0)
	edit:SetMaxLetters(0)
	area:SetScrollChild(edit)
	return edit, area
end

ns.GOLD, ns.WHITE, ns.SOFT, ns.GREEN, ns.YELLOW, ns.TEAL, ns.BOOK = GOLD, WHITE, SOFT, GREEN, YELLOW, TEAL, BOOK
ns.complain, ns.refuseInCombat, ns.paint, ns.newText, ns.addTipLine, ns.hideTip = complain, refuseInCombat, paint, newText, addTipLine, hideTip
ns.itemLook, ns.newIcon, ns.newHeading, ns.newRow, ns.newEditBox = itemLook, newIcon, newHeading, newRow, newEditBox
