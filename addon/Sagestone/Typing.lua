-- The page where you type a question, with the options.
local _, ns = ...
local usable, plain, trim, newText = ns.usable, ns.plain, ns.trim, ns.newText

local WIDTH, HEIGHT = 500, 152
local HINT = "Type a question. Shift+click or Ctrl+click an item or quest to link it."

local frame, page, box, hint, sendButton

local function isEmpty() return trim(plain(box:GetText())) == "" end

local function refresh()
	hint:SetShown(box:GetText() == "")
	if sendButton then sendButton:SetEnabled(not isEmpty()) end
end

local function showTyping()
	ns.buildBox()
	ns.showPage(page)
	frame:SetSize(WIDTH, HEIGHT)
	frame:Show()
	refresh()
	-- Wait a frame so the key itself isn't typed into the box.
	C_Timer.After(0, function() if page:IsShown() then box:SetFocus() end end)
end

local function clearTyping() box:SetText("") end

local function send()
	if isEmpty() then ns.complain("Type a question first.") return end
	ns.ask(box:GetText(), {typed = true})
end

---------------------------------------------------------------------------
-- Links you click while typing
---------------------------------------------------------------------------
local lastLink, lastLinkTime

local function insertLink(link)
	if not (box and frame:IsShown() and page:IsShown() and box:HasFocus() and usable(link)) then return end
	if link == lastLink and GetTime() == lastLinkTime then return end -- the game can report one click twice
	lastLink, lastLinkTime = link, GetTime()
	box:Insert(link .. " ")
	refresh()
	-- The normal click can also open these; close them since we used the click.
	C_Timer.After(0, function()
		if StackSplitFrame and StackSplitFrame:IsShown() then StackSplitFrame:Hide() end
		if IsControlKeyDown() and DressUpFrame and DressUpFrame:IsShown() and not InCombatLockdown() then
			HideUIPanel(DressUpFrame)
		end
	end)
end

---------------------------------------------------------------------------
-- Building it
---------------------------------------------------------------------------
local function buildEditBox()
	local holder = CreateFrame("Frame", nil, page, "InsetFrameTemplate")
	holder:SetPoint("TOPLEFT", 16, -36)
	holder:SetPoint("TOPRIGHT", -16, -36)
	holder:SetHeight(66)
	holder:EnableMouse(true)
	local scroll
	box, scroll = ns.newEditBox(holder, WIDTH - 52)
	holder:SetScript("OnMouseDown", function() box:SetFocus() end)
	hint = holder:CreateFontString(nil, "OVERLAY", "GameFontDisable")
	hint:SetPoint("TOPLEFT", 12, -11)
	hint:SetPoint("TOPRIGHT", -12, -11)
	hint:SetJustifyH("LEFT")
	hint:SetText(HINT)

	box:SetScript("OnCursorChanged", function(_, _, y, _, height)
		local top, seen = scroll:GetVerticalScroll(), scroll:GetHeight()
		if -y < top then
			scroll:SetVerticalScroll(math.max(0, -y))
		elseif -y + height > top + seen then
			scroll:SetVerticalScroll(-y + height - seen)
		end
	end)
	box:SetScript("OnEnterPressed", function(self)
		if IsShiftKeyDown() then self:Insert("\n") else send() end
	end)
	box:SetScript("OnEscapePressed", function() frame:Hide() end)
	box:SetScript("OnTextChanged", refresh)
end

local function buildStorageCheck()
	local check = CreateFrame("CheckButton", nil, page, "UICheckButtonTemplate")
	check:SetSize(24, 24)
	check:SetPoint("BOTTOMLEFT", 14, 13)
	check:SetChecked(SagestoneDB.storage and true or false)
	check:SetScript("OnClick", function(self)
		SagestoneDB.storage = self:GetChecked() and true or false
		PlaySound(SOUNDKIT.IG_MAINMENU_OPTION_CHECKBOX_ON)
	end)
	local label = newText(page, "GameFontNormalSmall")
	label:SetPoint("LEFT", check, "RIGHT", 2, 0)
	label:SetText("Send bags and banks (with alts)")
end

local function buildSendButton()
	sendButton = CreateFrame("Button", nil, page, "UIPanelButtonTemplate")
	sendButton:SetSize(90, 24)
	sendButton:SetPoint("BOTTOMRIGHT", -16, 14)
	sendButton:SetText("Send")
	sendButton:SetScript("OnClick", send)
end

local function addSetChoices(root)
	local sets = ns.equipmentSets()
	if #sets == 0 then return end
	root:CreateTitle("Compare gear with")
	for _, set in ipairs(sets) do
		root:CreateCheckbox(set.name, function() return ns.isCompared(set) end, function()
			local compared = ns.isCompared(set)
			SagestoneDB.sets = SagestoneDB.sets or {}
			SagestoneDB.sets[set.name] = not compared
		end)
	end
	root:CreateDivider()
end

-- For things that are on until you turn them off. off: the name in SagestoneDB
local function addSwitch(root, text, off)
	root:CreateCheckbox(text, function() return not SagestoneDB[off] end, function() SagestoneDB[off] = not SagestoneDB[off] or nil end)
end

local function buildOptions()
	local menu = CreateFrame("DropdownButton", nil, page, "WowStyle1DropdownTemplate")
	menu:SetWidth(110)
	menu:SetPoint("RIGHT", sendButton, "LEFT", -8, 0)
	menu:SetSelectionText(function() return "Options" end)
	menu:SetupMenu(function(_, root)
		addSetChoices(root)
		ns.addSourceChoices(root)
		root:CreateDivider()
		root:CreateTitle("When hovering")
		addSwitch(root, "Show tooltips for chat links", "noTips")
		addSwitch(root, "Show the Sagestone key", "noHint")
	end)
end

ns.addPage(function(parent)
	frame = parent
	page = CreateFrame("Frame", nil, frame)
	page:SetAllPoints()
	local title = newText(page, "GameFontNormalMed2", ns.GOLD)
	title:SetPoint("TOPLEFT", 18, -14)
	title:SetText("Sagestone")
	buildEditBox()
	buildStorageCheck()
	buildSendButton()
	refresh()
	buildOptions()
	return page
end)

function Sagestone_Open() showTyping() end

ns.showTyping, ns.clearTyping, ns.insertLink = showTyping, clearTyping, insertLink
