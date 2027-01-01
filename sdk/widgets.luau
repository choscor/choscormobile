--!strict

local dates = require("@choscormobile/dates")
local env = require("@choscormobile/env")
local reactive = require("@choscormobile/reactive")
local system = require("@choscormobile/system")
local task = require("@choscormobile/task")

type Entry = { minute: number, link: string, view: any }
type Set = { kind: string, sizes: { [string]: number }, usual: { string }, most: number, entries: number, bytes: number, sent: string, all: { Widget } }
type Control = { name: string, title: string, icon: string, on: (() -> boolean)?, run: () -> () }
type Widget = { set: Set, name: string, title: string, about: string, sizes: { string }, views: (string) -> any, scope: any, written: string, due: boolean }

local widgets = {}

local MOST_BYTES = 64 * 1024
local MOST_CONTROLS = 8
local LONGEST_NAME = 64
local LONGEST_TITLE = 48
local LONGEST_ABOUT = 200
local LONGEST_LINK = 1024
local LATEST_MINUTE = 0xFFFFFFFF
local PAUSE = 1
local EPOCH = dates.date({ year = 1970, month = 1, day = 1 })

local home: Set = {
	kind = "widgets",
	sizes = { small = 0, medium = 1, large = 2 },
	usual = { "small" },
	most = 16,
	entries = 32,
	bytes = 256 * 1024,
	sent = "",
	all = {},
}
local live: Set = {
	kind = "live",
	sizes = { compact = 3, expanded = 4 },
	usual = { "compact", "expanded" },
	most = 2,
	entries = 1,
	bytes = 64 * 1024,
	sent = "",
	all = {},
}
local controls: { Control } = {}
local controlsSent = ""
local controlsDue = false
local opened: ((string) -> ())? = nil
local waiting = false
local ready = false

local function words(value: any, name: string, least: number, most: number): string
	if type(value) ~= "string" or #value < least or #value > most or string.find(value, "%c") then
		error(`a widget needs a {name} of {least} to {most} bytes on one line`, 3)
	end
	return value
end

local function readSizes(set: Set, sizes: any): { string }
	local found = {}
	for _, size in sizes or set.usual do
		if not set.sizes[size] then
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
		return set.sizes[left] < set.sizes[right]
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

local function checkName(all: { any }, most: number, name: any)
	if #all >= most then
		error(`an app can have at most {most} of these`, 3)
	end
	for _, known in all do
		if known.name == name then
			error(`two of these have the name '{name}'`, 3)
		end
	end
end

local function add(set: Set, name: any, options: any)
	if type(options) ~= "table" or type(options.views) ~= "function" then
		error("a widget needs a 'views' function", 3)
	end
	local widget: Widget = {
		set = set,
		name = name,
		title = words(options.title, "title", 1, LONGEST_TITLE),
		about = words(options.about or "", "description", 0, LONGEST_ABOUT),
		sizes = readSizes(set, options.sizes),
		views = options.views,
		scope = nil,
		written = "",
		due = false,
	}
	table.insert(set.all, widget)
	widgets.invalidate(widget)
end

function widgets.widget(name: any, options: any)
	words(name, "name", 1, LONGEST_NAME)
	checkName(home.all, home.most, name)
	add(home, name, options)
end

function widgets.liveCard(name: any, options: any)
	words(name, "name", 1, LONGEST_NAME)
	checkName(live.all, live.most, name)
	add(live, name, options)
end

local controlReader: any = {
	sources = {},
	invalidate = function()
		if not controlsDue then
			controlsDue = true
			wait()
		end
	end,
}

function widgets.quickControl(name: any, options: any)
	words(name, "name", 1, LONGEST_NAME)
	checkName(controls, MOST_CONTROLS, name)
	if type(options) ~= "table" or type(options.run) ~= "function" then
		error("a quick control needs a 'run' function", 2)
	end
	if options.on ~= nil and type(options.on) ~= "function" then
		error("'on' is a function that returns whether the quick control is on", 2)
	end
	table.insert(controls, {
		name = name,
		title = words(options.title, "title", 1, LONGEST_TITLE),
		icon = words(options.icon, "icon", 1, LONGEST_NAME),
		on = options.on,
		run = options.run,
	})
	controlReader.invalidate()
end

function widgets.onLink(action: any)
	if type(action) ~= "function" then
		error("onLink needs a function that gets the link", 2)
	end
	opened = action
end

function widgets.link(text: string)
	if opened then
		task.run(opened, text)
	end
end

function widgets.control(name: string)
	for _, control in controls do
		if control.name == name then
			task.run(control.run)
		end
	end
end

local function minuteOf(at: any, isEnd: boolean?): number
	local seconds = at or 0
	if type(at) == "table" then
		seconds = dates.between(EPOCH, at) - env.clock.zone * 60
	end
	if type(seconds) ~= "number" or seconds ~= seconds then
		error("a widget's entry starts at a date or a number of seconds", 0)
	end
	return math.clamp(if isEnd then math.ceil(seconds / 60) else seconds // 60, 0, LATEST_MINUTE)
end

local function readEntries(given: any, set: Set): { Entry }
	if not given then
		return {}
	end
	if type(given) ~= "table" then
		error("a widget's 'views' must return a view or a list of entries", 0)
	end
	if rawget(given, "kind") then
		return { { minute = 0, link = "", view = given } }
	end
	if set == live then
		if type(given.view) ~= "table" or not rawget(given.view, "kind") then
			error("a live card's 'views' must return a view, or a 'view' with the time it 'ends'", 0)
		end
		return { { minute = minuteOf(given.ends, true), link = "", view = given.view } }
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
		for _, entry in readEntries(faces[index], widget.set) do
			local part = string.pack("<I4s4s4", entry.minute, entry.link, write(widget, entry.view))
			if #parts >= widget.set.entries or #part > left then
				print(`the widget '{widget.name}' is too large, so its last entries are left out`)
				break
			end
			left -= #part
			table.insert(parts, part)
		end
		packed ..= string.pack("<I1s4", widget.set.sizes[size], table.concat(parts))
	end
	return packed
end

local function sendSet(set: Set, describe: (Widget) -> { any }, write: (Widget, any) -> string)
	local together: { string } = {}
	local total = 0
	for _, widget in set.all do
		if widget.due then
			widget.written = pack(widget, describe, write)
			widget.due = false
		end
		total += #widget.written + 4
		if total > set.bytes then
			print(`the widget '{widget.name}' is left out, because all widgets together are too large`)
			break
		end
		table.insert(together, string.pack("<s4", widget.written))
	end
	local found = table.concat(together)
	if found ~= set.sent then
		set.sent = found
		system.ask(set.kind, "", found)
	end
end

local function sendControls()
	if not controlsDue then
		return
	end
	local found = reactive.watch(controlReader, function()
		local parts: { string } = {}
		for _, control in controls do
			local state = if not control.on then 2 elseif control.on() then 1 else 0
			table.insert(parts, string.pack("<s4s4s4I1", control.name, control.title, control.icon, state))
		end
		return table.concat(parts)
	end)
	controlsDue = false
	if found ~= controlsSent then
		controlsSent = found
		system.ask("controls", "", found)
	end
end

function widgets.send(describe: (Widget) -> { any }, write: (Widget, any) -> string)
	if not ready and not (waiting and env.values.phase == "background") then
		return
	end
	ready = false
	sendSet(home, describe, write)
	sendSet(live, describe, write)
	sendControls()
end

return widgets
