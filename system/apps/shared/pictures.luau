--!strict
local ui = require("@choscormobile/ui")

export type File = { name: string, bytes: number }
export type Shown = { read state: "loading" | "ready" | "failed", read name: string }

local LARGEST_BYTES = 1024 * 1024
local LOADING: Shown = table.freeze({ state = "loading" :: "loading", name = "" })
local FAILED: Shown = table.freeze({ state = "failed" :: "failed", name = "" })

local function ready(name: string): Shown
	return table.freeze({ state = "ready" :: "ready", name = name })
end

local function forget(shown: Shown)
	if shown.state == "ready" then
		ui.phone.forgetPicture(shown.name)
	end
end

return function(width: number, height: number)
	local size: ui.Size = { width = width, height = height }
	local small: ui.Frame = { width = width, height = height }
	local shots: { [string]: ui.State<Shown> } = {}
	local bytes: { [string]: number } = {}
	local wanted: { string } = {}
	local whole: ui.State<Shown> = ui.state(LOADING)
	local open: string? = nil
	local isOpenLoaded = true
	local isWorking = false

	local function read(name: string): string?
		return if (bytes[name] or 0) <= LARGEST_BYTES then ui.files.picture(name) else nil
	end

	local function loadWhole(name: string)
		isOpenLoaded = true
		local picture = read(name)
		if open == name then
			whole.value = if picture then ready(picture) else FAILED
		elseif picture then
			ui.phone.forgetPicture(picture)
		end
	end

	local function loadSmall(name: string)
		local picture = read(name)
		local drawn = picture and ui.render(ui.Picture(picture, { fit = "cover" }):frame(small):clip(), size)
		if picture then
			ui.phone.forgetPicture(picture)
		end
		local shot = shots[name]
		if shot and table.find(wanted, name) then
			shot.value = if drawn then ready(drawn) else FAILED
		elseif drawn then
			ui.phone.forgetPicture(drawn)
		end
	end

	local function nextSmall(): string?
		for _, name in wanted do
			if shots[name].value.state == "loading" then
				return name
			end
		end
		return nil
	end

	local function work()
		while true do
			local name, opened = nextSmall(), open
			if opened and not isOpenLoaded then
				loadWhole(opened)
			elseif name then
				loadSmall(name)
			else
				break
			end
		end
		isWorking = false
	end

	local function start()
		if not isWorking then
			isWorking = true
			ui.task(work)
		end
	end

	local pictures = { whole = whole }

	function pictures.knows(files: { File })
		table.clear(bytes)
		for _, file in files do
			bytes[file.name] = file.bytes
			shots[file.name] = shots[file.name] or ui.state(LOADING)
		end
	end

	function pictures.open(name: string?)
		if open == name then
			return
		end
		open = name
		forget(whole.value)
		whole.value = LOADING
		isOpenLoaded = name == nil
		start()
	end

	function pictures.small(name: string): ui.View
		local shot = shots[name].value
		return ui.Stack({
			if shot.state == "ready"
				then ui.Picture(shot.name, { fit = "cover" }):frame(small)
				elseif shot.state == "failed" then ui.Icon("picture"):font(28):color("secondary")
				else false,
		})
			:frame(small)
			:background("surface")
			:clip()
			:onAppear(function()
				table.insert(wanted, name)
				start()
			end)
			:onDisappear(function()
				local place = table.find(wanted, name)
				if place then
					table.remove(wanted, place)
				end
				if not table.find(wanted, name) then
					forget(shots[name].value)
					shots[name].value = LOADING
				end
			end)
	end

	return pictures
end
