-- The page where you press Ctrl+C: what you asked, what the addon already knows, and the hidden block.
local _, ns = ...
local plain, trim, paint, newText = ns.plain, ns.trim, ns.paint, ns.newText
local GOLD, WHITE, SOFT, GREEN, YELLOW, BOOK = ns.GOLD, ns.WHITE, ns.SOFT, ns.GREEN, ns.YELLOW, ns.BOOK

local WIDTH = 380
local NOTE = "Interface\\Icons\\INV_Misc_Note_01"

local frame, page, heading, asked
local checkCard, checkHead, checkText -- the addon's own verdict
local press, copyBox
local block = "" -- what Ctrl+C copies, empty when there's nothing to copy
local fromTyping = false -- whether Esc goes back to a typed question

---------------------------------------------------------------------------
-- What it says
---------------------------------------------------------------------------
-- Icon, colour, name and short wording for the top of the box.
local function headline(question)
	local item = question:match("|H(item:.-)|h")
	local kind = item and "item" or question:match("|H(%a+):.-|h.-|h")
	if not kind then return BOOK, GOLD, "Your question", trim(plain(question)) end
	local name = question:match("|H" .. kind .. ":.-|h%[?(.-)%]?|h") or "?"
	-- It is named above, so leave it out of the wording.
	local words = trim(plain((question:gsub("|c[^|]*|H" .. kind .. ":.-|h.-|h|r", "", 1))))
	for _, known in pairs(ns.QUESTIONS) do
		-- An item's question can have more after it that isn't worth showing. After a quest's there is only what you typed.
		if known.short and (words == known.ask or item and words:find(known.ask, 1, true)) then words = known.short break end
	end
	if item then
		local icon, color = ns.itemLook(item)
		return icon, color, name, words
	end
	return kind == "quest" and NOTE or BOOK, GOLD, plain(name), words
end

local VERDICT_COLORS = {
	["KEEP"] = YELLOW, ["USEFUL"] = YELLOW, ["IN YOUR LOG"] = YELLOW, ["NOT YET"] = YELLOW, ["NEEDS LEVEL"] = YELLOW,
	["PROBABLY SAFE"] = GREEN, ["YOU CAN"] = GREEN, ["READY"] = GREEN,
}
local function verdictColor(verdict)
	for start, color in pairs(VERDICT_COLORS) do
		if verdict:find("^" .. start) then return color end
	end
	return WHITE
end

-- "KEEP. A quest uses it." becomes a heading and a line. Returns the card's height.
local function fillCheckCard(verdict)
	local head, rest = verdict:match("^([%u%d%s]+)%.%s*(.*)$")
	checkHead:SetText(head and head:sub(1, 1) .. head:sub(2):lower() or "Quick check")
	paint(checkHead, verdictColor(verdict))
	checkText:SetText(rest or verdict)
	local height = 10 + checkHead:GetStringHeight() + 3 + checkText:GetStringHeight() + 10
	checkCard:SetHeight(height)
	return height
end

local function selectBlock()
	copyBox:SetText(block)
	copyBox:SetFocus()
	copyBox:SetCursorPosition(0)
	copyBox:HighlightText()
end

---------------------------------------------------------------------------
-- Showing and leaving it
---------------------------------------------------------------------------
-- verdict: the line for the box, or nil. typed: whether Esc goes back to the typed question.
local function offer(question, body, verdict, typed)
	ns.buildBox()
	block = ns.newBlock(body)
	fromTyping = typed
	local icon, color, name, words = headline(question)
	heading.show(icon, color, name)
	asked:SetText(words)
	local y = 16 + math.max(40, heading.name:GetStringHeight() + 3 + asked:GetStringHeight()) + 12
	checkCard:SetShown(verdict ~= nil)
	if verdict then
		local height = fillCheckCard(verdict)
		checkCard:SetPoint("TOPLEFT", 16, -y)
		y = y + height + 10
	end
	press:SetPoint("TOPLEFT", 16, -y)
	frame:SetSize(WIDTH, y + 60 + 16)
	ns.showPage(page)
	frame:Show()
	selectBlock()
end

-- about: see buildBody
local function ask(question, about)
	if ns.refuseInCombat() then return end
	local body, verdict = ns.buildBody(question, about)
	offer(question, body, verdict, about.typed)
end

local function dropBlock() block = "" end

local function cancel()
	dropBlock()
	copyBox:SetText("")
	if fromTyping then ns.showTyping() else frame:Hide() end
end

local function copied()
	dropBlock()
	copyBox:SetText("")
	if fromTyping then ns.clearTyping() end
	frame:Hide()
end

---------------------------------------------------------------------------
-- Building it
---------------------------------------------------------------------------
local function buildCheckCard()
	checkCard = CreateFrame("Frame", nil, page, "TooltipBackdropTemplate")
	checkCard:SetWidth(WIDTH - 32)
	checkHead = newText(checkCard, "GameFontNormalMed2", WHITE, WIDTH - 56)
	checkHead:SetPoint("TOPLEFT", 12, -10)
	checkText = newText(checkCard, "ChatFontNormal", WHITE, WIDTH - 56)
	checkText:SetPoint("TOPLEFT", checkHead, "BOTTOMLEFT", 0, -3)
end

local function buildPress()
	press = CreateFrame("Frame", nil, page, "InsetFrameTemplate")
	press:SetSize(WIDTH - 32, 60)
	press:EnableMouse(true)
	press:SetScript("OnMouseDown", selectBlock)
	local big = press:CreateFontString(nil, "OVERLAY", "GameFontNormalLarge")
	big:SetPoint("CENTER", 0, 8)
	local small = press:CreateFontString(nil, "OVERLAY", "GameFontHighlightSmall")
	small:SetPoint("TOP", big, "BOTTOM", 0, -5)
	small:SetText("Esc to cancel")

	-- The block still copies, but nobody needs to see it: one pixel shows, in a clear colour.
	local area
	copyBox, area = ns.newEditBox(press, WIDTH - 52)
	area:ClearAllPoints()
	area:SetPoint("BOTTOMRIGHT", -6, 6)
	area:SetSize(1, 1)
	copyBox:SetAlpha(0)
	copyBox:SetTextColor(0, 0, 0, 0)
	copyBox:SetHighlightColor(0, 0, 0, 0)
	copyBox:EnableMouse(false)
	copyBox:SetScript("OnEditFocusGained", function() big:SetText("Press Ctrl+C to ask") end)
	copyBox:SetScript("OnEditFocusLost", function() big:SetText("Click here, then press Ctrl+C") end)
	copyBox:SetScript("OnEscapePressed", cancel)
	copyBox:SetScript("OnTextChanged", function(_, userInput)
		if userInput and block ~= "" then selectBlock() end -- keep the block intact
	end)
	copyBox:SetScript("OnKeyDown", function(_, key)
		if key ~= "C" or not IsControlKeyDown() or block == "" then return end
		local sent = block
		C_Timer.After(0.2, function() -- let the game finish copying first
			if block == sent then copied() end
		end)
	end)
end

ns.addPage(function(parent)
	frame = parent
	page = CreateFrame("Frame", nil, frame)
	page:SetAllPoints()
	page:Hide()
	local width = WIDTH - 68 - 16
	heading = ns.newHeading(page, width)
	asked = newText(page, "GameFontHighlight", SOFT, width)
	asked:SetPoint("TOPLEFT", heading.name, "BOTTOMLEFT", 0, -3)
	asked:SetMaxLines(3)
	buildCheckCard()
	buildPress()
	return page
end)

ns.ask, ns.offer, ns.dropBlock = ask, offer, dropBlock
