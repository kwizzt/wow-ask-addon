-- What the mouse is over: links in chat, items anywhere, quests in the log and tracker, recipes.
local _, ns = ...
local usable, plain, trim, try, positive = ns.usable, ns.plain, ns.trim, ns.try, ns.positive
local QUESTIONS = ns.QUESTIONS

---------------------------------------------------------------------------
-- Links in chat
---------------------------------------------------------------------------
local ASKABLE = {item = true, quest = true, spell = true, enchant = true, achievement = true, currency = true}
local chatLink -- {link = ..., frame = ...} while the mouse is over a link in chat
local clickedLink -- the last link you clicked, shown in the game's own pinned tooltip

-- The whole coloured link, from the two pieces the game passes around.
local function fullLink(link, text)
	if not (usable(link) and ASKABLE[link:match("^(%a+):") or ""]) then return nil end
	if not usable(text) then return nil end
	if text:find("|H", 1, true) then text = text:match("|h(.-)|h") or "?" end
	text = plain(text)
	return "|cffffffff|H" .. link .. "|h" .. (text:find("^%[") and text or "[" .. text .. "]") .. "|h|r"
end

local KEY_HINT = "Ask Sagestone"
local function addKeyHint(tooltip, words)
	if SagestoneDB.noHint then return end
	local key = try(GetBindingKey, "SAGESTONE_HOVER")
	if not usable(key) then return end
	local name = try(GetBindingText, key)
	ns.addTipLine(tooltip, (usable(name) and name or key) .. ": " .. words)
	tooltip:Show() -- makes room for the line
end

local function overChatLink(_, chat, link, text)
	local full = fullLink(link, text)
	chatLink = full and {link = full, frame = chat} or nil
	if not full or SagestoneDB.noTips then return end
	GameTooltip:SetOwner(chat, "ANCHOR_CURSOR_RIGHT")
	if pcall(GameTooltip.SetHyperlink, GameTooltip, link) then
		GameTooltip:Show()
		addKeyHint(GameTooltip, KEY_HINT)
	else
		GameTooltip:Hide()
	end
end

local function leftChatLink(_, chat)
	chatLink = nil
	if GameTooltip:GetOwner() == chat then GameTooltip:Hide() end
end

local function overRecipe(_, row)
	if SagestoneDB.noHint then return end
	-- The game only shows a tooltip here when the name is cut off.
	if not GameTooltip:IsShown() then GameTooltip:SetOwner(row, "ANCHOR_RIGHT") end
	addKeyHint(GameTooltip, "How many to buy?")
end

local function watchLinks()
	if EventRegistry then
		EventRegistry:RegisterCallback("ChatFrame.OnHyperlinkEnter", overChatLink, "Sagestone")
		EventRegistry:RegisterCallback("ChatFrame.OnHyperlinkLeave", leftChatLink, "Sagestone")
		EventRegistry:RegisterCallback("QuestMapLogTitleButton.OnEnter", function() addKeyHint(GameTooltip, KEY_HINT) end, "Sagestone")
		EventRegistry:RegisterCallback("Professions.RecipeListOnEnter", overRecipe, "Sagestone")
	end
	if SetItemRef then
		hooksecurefunc("SetItemRef", function(link, text) clickedLink = fullLink(link, text) or clickedLink end)
	end
end

---------------------------------------------------------------------------
-- Under the mouse
---------------------------------------------------------------------------
local function mouseIsOver(what)
	return what and what:IsShown() and what:IsMouseOver()
end

-- Walks up from whatever is under the mouse until test(spot, below) returns something, and returns that.
-- below: the spot it came from
local MAX_DEPTH = 12
local function underMouse(test)
	for _, spot in ipairs(try(GetMouseFoci) or {}) do
		local depth, below = 0, nil
		while type(spot) == "table" and depth < MAX_DEPTH do
			if try(spot.IsForbidden, spot) then break end
			local found, exact = test(spot, below)
			if found then return found, exact end
			below, spot, depth = spot, try(spot.GetParent, spot), depth + 1
		end
	end
end

local function questOf(spot)
	if spot == QuestFrame then return positive(try(GetQuestID)) end
	local id = positive(spot.questID) or type(spot.info) == "table" and positive(spot.info.questID)
	if id then return id end
	-- The game's tracker, then Questie's.
	if type(spot.parentModule) == "table" and try(spot.parentModule.MatchesTag, spot.parentModule, "quest") then id = positive(spot.id) end
	return id or type(spot.Quest) == "table" and positive(spot.Quest.Id)
end

-- The recipe in the profession window, and whether the mouse is right on it
-- (its row or its icon) rather than somewhere else on its page.
local function recipeOf(spot, below)
	local data = try(spot.GetElementData, spot)
	if type(data) == "table" and data.GetData then data = try(data.GetData, data) end
	local info = type(data) == "table" and data.recipeInfo
	local id = type(info) == "table" and positive(info.recipeID)
	if id then return id, true end
	id = type(spot.recipeSchematic) == "table" and positive(spot.recipeSchematic.recipeID)
	return id, below ~= nil and below == spot.OutputIcon
end

-- Returns the link, and whether it was posted in chat rather than something of yours.
local function hoveredLink()
	if chatLink and mouseIsOver(chatLink.frame) then return chatLink.link, true end
	if clickedLink and mouseIsOver(ItemRefTooltip) then return clickedLink, true end
	if GameTooltip:IsShown() then
		local _, link = try(TooltipUtil and TooltipUtil.GetDisplayedItem, GameTooltip)
		if not usable(link) then _, link = try(GameTooltip.GetItem, GameTooltip) end
		if usable(link) then return link, false end
	end
	local quest = underMouse(questOf)
	if quest then
		return string.format("|cffffff00|Hquest:%d:%d|h[%s]|h|r", quest, positive(ns.field("Quest", quest, "questLevel")) or 0,
			ns.readQuestLog()[quest] or ns.questName(quest) or "Quest " .. quest), false
	end
end

---------------------------------------------------------------------------
-- The key
---------------------------------------------------------------------------
-- What the tooltip says below its first line, which is the name.
local function tooltipLines()
	local lines = {}
	if not GameTooltip:IsShown() then return lines end
	for i = 2, try(GameTooltip.NumLines, GameTooltip) or 0 do
		local left = _G["GameTooltipTextLeft" .. i]
		local text = left and trim(plain(try(left.GetText, left)))
		if text and text ~= "" and not text:find(": " .. KEY_HINT .. "$") then lines[#lines + 1] = text end
	end
	return lines
end

local function questionFor(kind, id, link, posted)
	if kind == "quest" then return ns.readQuestLog()[id] and QUESTIONS.myQuest or QUESTIONS.otherQuest end
	if kind ~= "item" then return QUESTIONS.other end
	if ns.slotsFor(link) then return #ns.comparedSets() > 0 and QUESTIONS.gear or QUESTIONS.gearWithoutSets end
	return posted and QUESTIONS.postedItem or QUESTIONS.bagItem
end

-- One key for everything: it asks about what the mouse is over, and anywhere else you can type.
function Sagestone_AskHovered()
	local link, posted = hoveredLink()
	local recipe, exact = underMouse(recipeOf)
	if (exact or not link) and ns.openRecipe(recipe) then return end
	if not link then Sagestone_Open() return end
	local kind, id = link:match("|H(%a+):(%d+)")
	id = tonumber(id)
	-- Recipes linked in chat are enchant links, whatever the profession.
	if kind == "enchant" and ns.openRecipe(id) then return end
	local about = {id = kind == "item" and id or nil, lines = tooltipLines(), posted = posted}
	local question = link .. " " .. questionFor(kind, id, link, posted).ask
	-- Wait a frame so the key itself isn't typed into the box.
	C_Timer.After(0, function() ns.ask(question, about) end)
end

ns.watchLinks = watchLinks
