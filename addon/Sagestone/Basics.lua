-- Sagestone: builds a marked block of text for you to copy. The Sagestone app
-- answers it over the game. It never touches the network or the clipboard itself.
--
-- The files share one table, ns, and load in the order Sagestone.toc lists them. Each takes what
-- it needs from earlier files at its top, and ends with what it offers to the others.
local _, ns = ...

---------------------------------------------------------------------------
-- Text
---------------------------------------------------------------------------
local function usable(v)
	if v == nil then return false end
	if issecretvalue and issecretvalue(v) then return false end
	return type(v) == "string" and v ~= ""
end

local function plain(s)
	if not usable(s) then return "" end
	s = s:gsub("|H.-|h(.-)|h", "%1")
	s = s:gsub("|c%x%x%x%x%x%x%x%x", ""):gsub("|cn.-:", ""):gsub("|r", "")
	s = s:gsub("|T.-|t", ""):gsub("|A.-|a", ""):gsub("|n", "\n")
	s = s:gsub("|", "/"):gsub("\r", "")
	-- Nothing inside the block may look like one of our markers.
	s = s:gsub("%[%[", "["):gsub("%]%]", "]")
	return s
end

local function trim(s)
	return (s:gsub("^%s+", ""):gsub("%s+$", ""))
end

local function oneLine(s)
	return (trim(plain(s)):gsub("%s*\n%s*", " "))
end

---------------------------------------------------------------------------
-- Asking the game, which can fail or answer with something else
---------------------------------------------------------------------------
local function try(fn, ...)
	if type(fn) ~= "function" then return nil end
	local ok, a, b, c, d, e, f = pcall(fn, ...)
	if ok then return a, b, c, d, e, f end
end

local function positive(v)
	if issecretvalue and issecretvalue(v) then return nil end
	return type(v) == "number" and v > 0 and v or nil
end

local function eachOf(list, fn)
	if type(list) == "table" then for _, v in pairs(list) do fn(v) end end
end

-- Goes through a long list a few milliseconds per frame, so the game doesn't stutter.
-- wanted: asked before each part, to stop halfway. It can be left out.
local function overFrames(list, fn, done, wanted)
	local at = 1
	local function step()
		if wanted and not wanted() then return end
		local stop = debugprofilestop() + 3
		while list[at] do
			fn(list[at])
			at = at + 1
			if debugprofilestop() > stop then break end
		end
		if list[at] then C_Timer.After(0, step) else done() end
	end
	step()
end

ns.usable, ns.plain, ns.trim, ns.oneLine = usable, plain, trim, oneLine
ns.try, ns.positive, ns.eachOf, ns.overFrames = try, positive, eachOf, overFrames
