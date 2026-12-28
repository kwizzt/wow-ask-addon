-- Startup, your keys and /ss. This file loads last.
local _, ns = ...

-- WoW finds files that an update added only when it starts, so after a /reload some can be missing.
-- One thing from each of the other files:
for _, name in ipairs({"plain", "itemKind", "priceOf", "questCheck", "compareGear", "whereIs", "describeQuest", "buildBody", "readRecipe",
	"newText", "addSourceChoices", "buildBox", "showTyping", "ask", "openRecipe", "watchLinks", "sortBags", "markItems", "cleanUp"}) do
	if not ns[name] then
		local function tell() print("Sagestone was updated. Restart WoW to use it: /reload isn't enough this time.") end
		Sagestone_AskHovered, Sagestone_Open = tell, tell -- what your keys call
		tell()
		return
	end
end

BINDING_NAME_SAGESTONE_HOVER = "Ask about item, quest or recipe, or type"
BINDING_NAME_SAGESTONE_OPEN = "Type a question"

-- Your keys from before 0.17.0, which WoW saved under other names. See app/src/old.rs for when this can go.
local function moveKeys()
	if InCombatLockdown and InCombatLockdown() then return end -- the next login does it
	local moved
	for _, what in ipairs({"HOVER", "OPEN"}) do
		local keys = {GetBindingKey("ASKCLAUDE_" .. what)}
		if not GetBindingKey("SAGESTONE_" .. what) then
			for _, key in ipairs(keys) do moved = SetBinding(key, "SAGESTONE_" .. what) or moved end
		end
	end
	if moved then SaveBindings(GetCurrentBindingSet()) end
end

local function watchClicks()
	-- Shift+click. Either name may be the one the game uses.
	if ChatFrameUtil and ChatFrameUtil.InsertLink then hooksecurefunc(ChatFrameUtil, "InsertLink", ns.insertLink) end
	if ChatEdit_InsertLink then hooksecurefunc("ChatEdit_InsertLink", ns.insertLink) end
	ns.watchLinks()
	-- Ctrl+click.
	if HandleModifiedItemClick then
		hooksecurefunc("HandleModifiedItemClick", function(link)
			if IsControlKeyDown() then ns.insertLink(link) end
		end)
	end
end

local loader = CreateFrame("Frame")
loader:RegisterEvent("ADDON_LOADED")
loader:SetScript("OnEvent", function(self, _, name)
	if name ~= "Sagestone" then return end
	self:UnregisterEvent("ADDON_LOADED")
	SagestoneDB = SagestoneDB or {}
	-- Give Questie time to finish its own startup first.
	C_Timer.After(15, ns.buildQuestIndex)
	C_Timer.After(20, ns.loadBagnonNames)
	ns.addBagButtons()
	ns.watchProfessions()
	C_Timer.After(3, function() ns.try(moveKeys) end)
	watchClicks()
end)

SLASH_SAGESTONE1 = "/ss"
SlashCmdList.SAGESTONE = function(msg)
	msg = ns.trim(msg or ""):lower()
	if msg == "hover" then Sagestone_AskHovered()
	elseif msg == "clean" or msg == "cleanup" then ns.cleanUp()
	else Sagestone_Open() end
end
