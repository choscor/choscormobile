--!strict

local reactive = require("@choscormobile/reactive")
local system = require("@choscormobile/system") :: any
local view = require("@choscormobile/view") :: any

export type Installed = { id: number, name: string, icon: string, color: string }
export type Card = { id: number, x: number, y: number, width: number, height: number }
export type Place = {
	view: "home" | "switcher" | "app" | "lock",
	lock: ("wait" | "new" | "closed" | "checking" | "failed")?,
	wrong: number?,
	rest: number?,
	key: number?,
	front: number?,
	stopped: number?,
	silent: number?,
	cards: { Card },
}

local home = {}

local installed: reactive.State<{ Installed }> = reactive.state({} :: { Installed })
local place: reactive.State<Place> = reactive.state({ view = "home", cards = {} } :: Place)

function home.apps(): { Installed }
	return installed.value
end

function home.place(): Place
	return place.value
end

function home.Widget(name: string): any
	local made = view.new("Frame")
	made.text = name
	return made
end

function home.open(id: number)
	system.ask("launch", tostring(id))
end

function home.close(id: number)
	system.ask("close", tostring(id))
end

function home.back()
	system.ask("home", "")
end

function home.lock()
	system.ask("lock", "")
end

function home.unlock(passcode: string)
	system.ask("unlock", passcode)
end

function home.dismiss()
	system.ask("dismiss", "")
end

local function readApps(text: string): { Installed }
	local found = {}
	for id, icon, color, name in string.gmatch(text, "(%d+)\t([^\t\n]*)\t([^\t\n]*)\t([^\n]*)") do
		table.insert(found, { id = tonumber(id) or 0, icon = icon, color = color, name = name })
	end
	return found
end

local function readPlace(text: string): Place
	local found: any = { view = "home", cards = {} }
	for name, value in string.gmatch(text, "(%w+)=(%S+)") do
		if name == "card" then
			local parts = string.split(value, ",")
			local function at(index: number): number
				return tonumber(parts[index]) or 0
			end
			table.insert(found.cards, { id = at(1), x = at(2), y = at(3), width = at(4), height = at(5) })
		else
			found[name] = tonumber(value) or value
		end
	end
	return found
end

function home.update(name: string, text: string)
	if name == "apps" then
		installed.value = readApps(text)
	elseif name == "place" then
		place.value = readPlace(text)
	end
end

return home
