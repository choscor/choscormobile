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
export type Size = "small" | "medium" | "large"
export type Placed = { number: number, app: number, index: number?, size: Size }
export type Known = { app: number, index: number, title: string, sizes: { Size } }
export type Board = { placed: { Placed }, known: { Known } }
export type Live = { app: number, index: number, title: string, sizes: { "compact" | "expanded" } }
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
	connects: number?,
	silent: number?,
	rings: { number },
	texts: { app: number, count: number }?,
	cards: { Card },
}

local home = {}

local installed: reactive.State<{ Installed }> = reactive.state({} :: { Installed })
local offered: reactive.State<Offer?> = reactive.state(nil :: Offer?)
local place: reactive.State<Place> = reactive.state({ view = "home", rings = {}, cards = {} } :: Place)

local board: reactive.State<Board> = reactive.state({ placed = {}, known = {} } :: Board)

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

local live: reactive.State<{ Live }> = reactive.state({} :: { Live })

function home.live(): { Live }
	return live.value
end

function home.LiveCard(card: Live, size: "compact" | "expanded"): view.View
	return home.Widget(`{card.app} {card.index} {size}`)
end

function home.hideLive(app: number)
	system.ask("hide live", tostring(app))
end

function home.board(): Board
	return board.value
end

function home.placeWidget(known: Known, size: Size)
	system.ask("place widget", `{known.app} {known.index} {size}`)
end

function home.takeWidget(placed: Placed)
	system.ask("take widget", tostring(placed.number))
end

function home.openWidget(placed: Placed)
	if placed.index then
		system.ask("open widget", `{placed.app} {placed.index} {placed.size}`)
	else
		system.ask("launch", tostring(placed.app))
	end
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

function home.letConnect(id: number, isAllowed: boolean)
	system.ask("let connect", `{id} {if isAllowed then 1 else 0}`)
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

local function readLive(text: string): { Live }
	local found: any = {}
	for line in string.gmatch(text, "[^\n]+") do
		local app, index, title, sizes = table.unpack(string.split(line, "\t"))
		table.insert(found, {
			app = tonumber(app) or 0,
			index = tonumber(index) or 0,
			title = title,
			sizes = string.split(sizes, ","),
		})
	end
	return found
end

local function readBoard(text: string): Board
	local found: any = { placed = {}, known = {} }
	for line in string.gmatch(text, "[^\n]+") do
		local kind, first, second, third, fourth = table.unpack(string.split(line, "\t"))
		if kind == "placed" then
			table.insert(found.placed, {
				number = tonumber(first) or 0,
				app = tonumber(second) or 0,
				index = tonumber(third),
				size = fourth,
			})
		else
			table.insert(found.known, {
				app = tonumber(first) or 0,
				index = tonumber(second) or 0,
				title = third,
				sizes = string.split(fourth, ","),
			})
		end
	end
	return found
end

function home.update(name: string, text: string)
	if name == "apps" then
		installed.value, offered.value = readApps(text)
	elseif name == "place" then
		place.value = readPlace(text)
	elseif name == "widgets" then
		board.value = readBoard(text)
	elseif name == "live" then
		live.value = readLive(text)
	end
end

return home
