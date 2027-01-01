--!strict

local reactive = require("@choscormobile/reactive")
local system = require("@choscormobile/system") :: any
local view = require("@choscormobile/view") :: any

export type Installed = {
	id: number,
	name: string,
	vietnamese: string,
	icon: string,
	color: string,
	canRemove: boolean,
}
export type Offer = { app: Installed, refusal: string, updates: boolean }
export type Card = { id: number, x: number, y: number, width: number, height: number }
export type Place = {
	view: "home" | "switcher" | "app" | "lock",
	lock: ("wait" | "new" | "renew" | "closed" | "checking" | "failed")?,
	wrong: number?,
	rest: number?,
	key: number?,
	renews: number?,
	front: number?,
	dark: number?,
	asker: number?,
	stopped: number?,
	removes: number?,
	silent: number?,
	rings: { number },
	texts: { app: number, count: number }?,
	cards: { Card },
}

local home = {}

local installed: reactive.State<{ Installed }> = reactive.state({} :: { Installed })
local offered: reactive.State<Offer?> = reactive.state(nil :: Offer?)
local place: reactive.State<Place> = reactive.state({ view = "home", rings = {}, cards = {} } :: Place)

function home.apps(): { Installed }
	return installed.value
end

function home.offer(): Offer?
	return offered.value
end

function home.install()
	local offer = offered.value
	system.ask("install", if offer and offer.updates then tostring(offer.app.id) else "")
end

function home.decline()
	system.ask("decline", "")
end

function home.remove(id: number)
	system.ask("remove", tostring(id))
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

function home.keepPasscode()
	system.ask("keep passcode", "")
end

function home.lock()
	system.ask("lock", "")
end

function home.unlock(passcode: string)
	system.ask("unlock", passcode)
end

function home.silence(id: number)
	system.ask("silence", tostring(id))
end

function home.dismiss()
	system.ask("dismiss", "")
end

local function readApps(text: string): ({ Installed }, Offer?)
	local found = {}
	local offer: Offer? = nil
	for line in string.gmatch(text, "[^\n]+") do
		local kind, id, refusal, icon, color, name, vietnamese = table.unpack(string.split(line, "\t"))
		local app = {
			id = tonumber(id) or 0,
			name = name or "",
			vietnamese = vietnamese or "",
			icon = icon or "",
			color = color or "",
			canRemove = kind == "installed",
		}
		if kind == "offer" then
			offer = { app = app, refusal = refusal or "", updates = app.id ~= 0 }
		else
			table.insert(found, app)
		end
	end
	return found, offer
end

local function readPlace(text: string): Place
	local found: any = { view = "home", rings = {}, cards = {} }
	for name, value in string.gmatch(text, "(%w+)=(%S+)") do
		if name == "card" then
			local parts = string.split(value, ",")
			local function at(index: number): number
				return tonumber(parts[index]) or 0
			end
			table.insert(found.cards, { id = at(1), x = at(2), y = at(3), width = at(4), height = at(5) })
		elseif name == "ring" then
			table.insert(found.rings, tonumber(value) or 0)
		elseif name == "texts" then
			local app, count = string.match(value, "^(%d+),(%d+)$")
			found.texts = { app = tonumber(app) or 0, count = tonumber(count) or 0 }
		else
			found[name] = tonumber(value) or value
		end
	end
	return found
end

function home.update(name: string, text: string)
	if name == "apps" then
		installed.value, offered.value = readApps(text)
	elseif name == "place" then
		place.value = readPlace(text)
	end
end

return home
