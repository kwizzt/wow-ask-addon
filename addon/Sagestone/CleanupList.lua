-- The window with the bag cleanup. It only ever shows a list: selling and destroying is up to you.
local _, ns = ...
local money, paint, newText, itemLook = ns.money, ns.paint, ns.newText, ns.itemLook
local GOLD, WHITE, SOFT = ns.GOLD, ns.WHITE, ns.SOFT

local WIDTH, TALLEST, INNER = 330, 470, 278
local MAX_ASKED = 25

local panel, summary, area, content, askButton
local heads, rows = {}, {}
local open = {sell = true, auction = true, destroy = true, ask = true} -- the groups that aren't folded
local sorted -- from sortBags
local pointed -- the item whose row the mouse is on
local beside -- the bag window it opened next to
local waiting = false -- for the quest database, to sort again with it

local refresh -- set below, since a click on a row's group draws the list again

local function mark() ns.markItems(panel:IsVisible() and sorted and sorted.places, pointed) end

---------------------------------------------------------------------------
-- The rows
---------------------------------------------------------------------------
local function newHead()
	local head = ns.newRow(content, INNER, 24)
	head.bar = head:CreateTexture(nil, "ARTWORK")
	head.bar:SetPoint("LEFT")
	head.bar:SetSize(3, 18)
	head.text = newText(head, "GameFontNormal")
	head.text:SetPoint("LEFT", 10, 0)
	head.sign = newText(head, "GameFontHighlightSmall", SOFT)
	head.sign:SetPoint("RIGHT", -4, 0)
	head:SetScript("OnClick", function(self)
		open[self.key] = not open[self.key]
		PlaySound(SOUNDKIT.IG_MAINMENU_OPTION_CHECKBOX_ON)
		refresh()
	end)
	return head
end

local function overRow(self)
	local item = self.item
	pointed = item
	mark()
	GameTooltip:SetOwner(self, "ANCHOR_RIGHT")
	if pcall(GameTooltip.SetBagItem, GameTooltip, item.bag, item.slot) then
		ns.addTipLine(GameTooltip, item.why, true) -- in full, if the row cut it off
		if item.price then ns.addTipLine(GameTooltip, item.price, true) end
		GameTooltip:Show()
	end
end

local function leftRow()
	pointed = nil
	mark()
	GameTooltip:Hide()
end

local function newItemRow()
	local row = ns.newRow(content, INNER, 32)
	row.icon = ns.newIcon(row, 24, "LEFT", 10, 0)
	row.total = newText(row, "GameFontHighlightSmall", GOLD, 62)
	row.total:SetJustifyH("RIGHT")
	row.total:SetPoint("RIGHT", -4, 7)
	row.name = newText(row, "GameFontHighlight", WHITE, INNER - 46)
	row.name:SetPoint("LEFT", row.icon, "RIGHT", 7, 7)
	row.name:SetMaxLines(1)
	row.why = newText(row, "GameFontHighlightSmall", SOFT, INNER - 46)
	row.why:SetPoint("LEFT", row.icon, "RIGHT", 7, -7)
	row.why:SetMaxLines(1)
	row:SetScript("OnEnter", overRow)
	row:SetScript("OnLeave", leftRow)
	row:SetScript("OnClick", function(self)
		if HandleModifiedItemClick then HandleModifiedItemClick(self.item.link) end
	end)
	return row
end

local function fillHead(head, group, items)
	head.key = group.key
	local total = 0
	for _, item in ipairs(items) do total = total + (item.total or 0) end
	head.text:SetText(group.name .. " (" .. #items .. ")" .. (total > 0 and ": about " .. money(total) or ""))
	head.bar:SetColorTexture(group.color[1], group.color[2], group.color[3])
	paint(head.text, group.color)
	head.sign:SetText(open[group.key] and "Hide" or "Show")
end

local function fillRow(row, item)
	local _, color = itemLook(item.link)
	row.item = item
	row.icon:SetTexture(item.icon)
	row.name:SetText(item.name .. (item.count > 1 and " x" .. item.count or "") .. (item.stacks > 1 and " (" .. item.stacks .. " slots)" or ""))
	paint(row.name, color)
	row.total:SetText(item.total and money(item.total) or "")
	row.name:SetWidth(INNER - 46 - (item.total and 66 or 0))
	row.why:SetText(item.why)
end

---------------------------------------------------------------------------
-- The list
---------------------------------------------------------------------------
-- Returns how tall it is.
local function drawGroups()
	local y, headsUsed, rowsUsed = 0, 0, 0
	for _, group in ipairs(ns.GROUPS) do
		local items = sorted.groups[group.key]
		if #items > 0 then
			headsUsed = headsUsed + 1
			heads[headsUsed] = heads[headsUsed] or newHead()
			local head = heads[headsUsed]
			fillHead(head, group, items)
			head:SetPoint("TOPLEFT", 0, -y)
			head:Show()
			y = y + 24
			for _, item in ipairs(open[group.key] and items or {}) do
				rowsUsed = rowsUsed + 1
				rows[rowsUsed] = rows[rowsUsed] or newItemRow()
				local row = rows[rowsUsed]
				fillRow(row, item)
				row:SetPoint("TOPLEFT", 0, -y)
				row:Show()
				y = y + 32
			end
			y = y + 6
		end
	end
	for i = headsUsed + 1, #heads do heads[i]:Hide() end
	for i = rowsUsed + 1, #rows do rows[i]:Hide() end
	return y
end

local function summaryText()
	local free = sorted.free
	return (free == 0 and "Nothing to clear out." or free == 1 and "1 slot to free." or free .. " slots to free.")
		.. (sorted.questsRead and "" or ns.hasQuestDB() and " Still reading quests, so quest items aren't checked yet."
			or " Without Questie, quest items can't be checked.")
end

function refresh()
	pointed = nil
	sorted = ns.sortBags()
	summary:SetText(summaryText())
	local height = drawGroups()
	content:SetHeight(math.max(1, height))

	local unsure = #sorted.groups.ask
	askButton:SetShown(unsure > 0)
	askButton:SetText(unsure == 1 and "Ask Sagestone about it" or "Ask Sagestone about " .. (unsure > MAX_ASKED and "the first " .. MAX_ASKED or "these " .. unsure))
	local top, bottom = 42 + summary:GetStringHeight() + 10, unsure > 0 and 50 or 16
	area:SetPoint("TOPLEFT", 16, -top)
	area:SetPoint("BOTTOMRIGHT", -36, bottom)
	panel:SetHeight(math.min(TALLEST, top + math.max(40, height) + bottom))
	mark()
end

---------------------------------------------------------------------------
-- One question for everything the addon couldn't decide.
---------------------------------------------------------------------------
-- quests: what questCheck says about it
local function describeUnsure(item, quests, parts)
	parts[#parts + 1] = "\nItem in my bags (ID " .. item.id .. ", I have " .. item.count .. (item.bound and ", soulbound" or "") .. "):\n" .. ns.tooltipText(item.link)
	parts[#parts + 1] = "The addon wasn't sure: " .. item.why
	if not item.bound then parts[#parts + 1] = ns.priceNote(item.id, item.link) end
	if #quests.lines > 0 then parts[#parts + 1] = table.concat(quests.lines, "\n") end
end

local function askUnsure()
	if ns.refuseInCombat() then return end
	local items, objectives = sorted.groups.ask, ns.readObjectives()
	local asked = math.min(#items, MAX_ASKED)
	local question = "What should I do with " .. (#items == 1 and "this item" or "these " .. asked .. " items") .. " from my bags?"
	local parts = {"Question: " .. question, "For each one: keep, sell to a vendor, auction or destroy, and why. If you aren't sure, say keep."}
	local unknownQuest = false
	for i = 1, asked do
		local item = items[i]
		local quests = ns.questCheck(item.id, item.name, item.class, objectives)
		describeUnsure(item, quests, parts)
		unknownQuest = unknownQuest or quests.word == "unknown" and item.class == 12
	end
	if #items > asked then parts[#parts + 1] = "\n(" .. #items - asked .. " more items not listed.)" end
	local ids = unknownQuest and ns.completedIDs()
	if ids then parts[#parts + 1] = "\nIf you find which quest an item belongs to, " .. ns.FINISHED_IDS .. ids end
	parts[#parts + 1] = ns.character()
	ns.offer(question, table.concat(parts, "\n"), nil, false)
end

---------------------------------------------------------------------------
-- The window
---------------------------------------------------------------------------
local function buildPanel()
	panel = CreateFrame("Frame", "SagestoneCleanup", UIParent)
	panel:Hide()
	panel:SetSize(WIDTH, TALLEST)
	panel:SetFrameStrata("HIGH")
	panel:SetToplevel(true)
	panel:SetClampedToScreen(true)
	panel:EnableMouse(true)
	CreateFrame("Frame", nil, panel, "DialogBorderDarkTemplate"):SetAllPoints()
	tinsert(UISpecialFrames, "SagestoneCleanup") -- Esc closes it
	local title = newText(panel, "GameFontNormalMed2", GOLD)
	title:SetPoint("TOPLEFT", 18, -16)
	title:SetText("Clean up bags")
	local close = CreateFrame("Button", nil, panel, "UIPanelCloseButton")
	close:SetPoint("TOPRIGHT", -8, -8)
	close:SetScript("OnClick", function() panel:Hide() end)
	summary = newText(panel, "GameFontHighlight", SOFT, WIDTH - 36)
	summary:SetPoint("TOPLEFT", 18, -40)
	area = CreateFrame("ScrollFrame", nil, panel, "ScrollFrameTemplate")
	content = CreateFrame("Frame", nil, area)
	content:SetSize(INNER, 1)
	area:SetScrollChild(content)
	askButton = CreateFrame("Button", nil, panel, "UIPanelButtonTemplate")
	askButton:SetSize(WIDTH - 32, 26)
	askButton:SetPoint("BOTTOMLEFT", 16, 16)
	askButton:SetScript("OnClick", askUnsure)

	-- Follows your bags while it's open, and closes with them.
	panel:RegisterEvent("BAG_UPDATE_DELAYED")
	panel:SetScript("OnEvent", function() if panel:IsVisible() then refresh() end end)
	local passed = 0
	panel:SetScript("OnUpdate", function(_, seconds)
		passed = passed + seconds
		if passed < 0.4 then return end
		passed = 0
		if beside and not beside:IsVisible() then panel:Hide() return end
		if waiting and ns.questsRead() then waiting = false refresh() end
		mark()
	end)
	panel:SetScript("OnShow", function() PlaySound(SOUNDKIT.IG_QUEST_LOG_OPEN) end)
	panel:SetScript("OnHide", function()
		pointed = nil
		mark()
		PlaySound(SOUNDKIT.IG_QUEST_LOG_CLOSE)
	end)
end

-- To the left of the open bag window if that fits, otherwise to its right.
local function placePanel()
	local room
	beside, room = ns.openBagWindow()
	panel:ClearAllPoints()
	if not beside then
		panel:SetPoint("CENTER")
	elseif beside:GetLeft() * beside:GetEffectiveScale() > (WIDTH + room) * panel:GetEffectiveScale() then
		panel:SetPoint("TOPRIGHT", beside, "TOPLEFT", -room, 0)
	else
		panel:SetPoint("TOPLEFT", beside, "TOPRIGHT", 6, 0)
	end
end

-- Opens it, or closes it if it is open.
function Sagestone_CleanUp()
	if panel and panel:IsShown() then panel:Hide() return end
	if ns.refuseInCombat() then return end
	if not panel then buildPanel() end
	placePanel()
	waiting = not ns.questsRead()
	panel:Show()
	refresh()
	-- Items of your sets that the game hadn't loaded yet have a level by now.
	C_Timer.After(1.5, function() if panel:IsVisible() and not pointed then refresh() end end)
end

ns.cleanUp = Sagestone_CleanUp
