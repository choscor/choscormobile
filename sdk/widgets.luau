--!strict

local dates = require("@choscormobile/dates")
local env = require("@choscormobile/env")
local system = require("@choscormobile/system")
local task = require("@choscormobile/task")

type Entry = { minute: number, link: string, view: any }
type Widget = { name: string, title: string, about: string, sizes: { string }, views: (string) -> any, scope: any, written: string, due: boolean }

local widgets = {}

local EXTENTS: { [string]: number } = { small = 0, medium = 1, large = 2 }
local MOST_WIDGETS = 16
local MOST_ENTRIES = 32
local MOST_BYTES = 64 * 1024
local MOST_TOGETHER = 256 * 1024
local LONGEST_NAME = 64
local LONGEST_TITLE = 48
local LONGEST_ABOUT = 200
local LONGEST_LINK = 1024
local LATEST_MINUTE = 0xFFFFFFFF
local PAUSE = 1
local EPOCH = dates.date({ year = 1970, month = 1, day = 1 })

local all: { Widget } = {}
local sent = ""
local waiting = false
local ready = false

local function words(value: any, name: string, least: number, most: number): string
	if type(value) ~= "string" or #value < least or #value > most or string.find(value, "%c") then
		error(`a widget needs a {name} of {least} to {most} bytes on one line`, 3)
	end
	return value
end

local function readSizes(sizes: any): { string }
	local found = {}
	for _, size in sizes or { "small" } do
		if not EXTENTS[size] then
			error(`there is no widget size '{size}'`, 3)
		end
		if not table.find(found, size) then
			table.insert(found, size)
		end
	end
	if #found == 0 then
		error("a widget needs at least one size", 3)
	end
	table.sort(found, function(left: string, right: string)
		return EXTENTS[left] < EXTENTS[right]
	end)
	return found
end

local function wait()
	if not waiting then
		waiting = true
		task.run(function()
			task.wait(PAUSE)
			waiting = false
			ready = true
		end)
	end
end

function widgets.invalidate(widget: Widget)
	if not widget.due then
		widget.due = true
		wait()
	end
end

function widgets.widget(name: any, options: any)
	words(name, "name", 1, LONGEST_NAME)
	if type(options) ~= "table" or type(options.views) ~= "function" then
		error("a widget needs a 'views' function", 2)
	end
	if #all >= MOST_WIDGETS then
		error(`an app can have {MOST_WIDGETS} widgets`, 2)
	end
	for _, known in all do
		if known.name == name then
			error(`two widgets have the name '{name}'`, 2)
		end
	end
	local widget: Widget = {
		name = name,
		title = words(options.title, "title", 1, LONGEST_TITLE),
		about = words(options.about or "", "description", 0, LONGEST_ABOUT),
		sizes = readSizes(options.sizes),
		views = options.views,
		scope = nil,
		written = "",
		due = false,
	}
	table.insert(all, widget)
	widgets.invalidate(widget)
end

local function minuteOf(at: any): number
	local seconds = at or 0
	if type(at) == "table" then
		seconds = dates.between(EPOCH, at) - env.clock.zone * 60
	end
	if type(seconds) ~= "number" or seconds ~= seconds then
		error("a widget's entry starts at a date or a number of seconds", 0)
	end
	return math.clamp(seconds // 60, 0, LATEST_MINUTE)
end

local function readEntries(given: any): { Entry }
	if type(given) ~= "table" then
		error("a widget's 'views' must return a view or a list of entries", 0)
	end
	if rawget(given, "kind") then
		return { { minute = 0, link = "", view = given } }
	end
	local byMinute: { [number]: Entry } = {}
	for _, entry in given do
		local link = entry.link or ""
		if type(link) ~= "string" or #link > LONGEST_LINK or string.find(link, "%c") then
			error(`a widget's link is text of at most {LONGEST_LINK} bytes on one line`, 0)
		end
		if type(entry.view) ~= "table" or not rawget(entry.view, "kind") then
			error("a widget's entry needs a view", 0)
		end
		local minute = minuteOf(entry.at)
		byMinute[minute] = { minute = minute, link = link, view = entry.view }
	end
	local entries = {}
	for _, entry in byMinute do
		table.insert(entries, entry)
	end
	table.sort(entries, function(left: Entry, right: Entry)
		return left.minute < right.minute
	end)
	return entries
end

local function pack(widget: Widget, describe: (Widget) -> { any }, write: (Widget, any) -> string): string
	local packed = string.pack("<s4s4s4", widget.name, widget.title, widget.about)
	local left = MOST_BYTES - #packed - #widget.sizes * 5
	local faces = describe(widget)
	for index, size in widget.sizes do
		local parts: { string } = {}
		for _, entry in readEntries(faces[index]) do
			local part = string.pack("<I4s4s4", entry.minute, entry.link, write(widget, entry.view))
			if #parts >= MOST_ENTRIES or #part > left then
				print(`the widget '{widget.name}' is too large, so its last entries are left out`)
				break
			end
			left -= #part
			table.insert(parts, part)
		end
		packed ..= string.pack("<I1s4", EXTENTS[size], table.concat(parts))
	end
	return packed
end

function widgets.send(describe: (Widget) -> { any }, write: (Widget, any) -> string)
	if not ready and not (waiting and env.values.phase == "background") then
		return
	end
	ready = false
	local together: { string } = {}
	local total = 0
	for _, widget in all do
		if widget.due then
			widget.written = pack(widget, describe, write)
			widget.due = false
		end
		total += #widget.written + 4
		if total > MOST_TOGETHER then
			print(`the widget '{widget.name}' is left out, because all widgets together are too large`)
			break
		end
		table.insert(together, string.pack("<s4", widget.written))
	end
	local found = table.concat(together)
	if found ~= sent then
		sent = found
		system.ask("widgets", "", found)
	end
end

return widgets
