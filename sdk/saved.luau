--!strict

local reactive = require("@choscormobile/reactive")

local saved = {}

local DEEPEST = 16
local unpack: (string, string, number) -> (any, any, any) = string.unpack :: any
local states: { [string]: any } = {}
local stored: { [string]: any } = {}
local changed: { [string]: true } = {}

local function write(value: any, parts: { string }, depth: number)
	local kind = type(value)
	if depth > DEEPEST then
		error("a saved value is nested too deeply", 0)
	elseif kind == "boolean" then
		table.insert(parts, if value then "T" else "F")
	elseif kind == "number" then
		table.insert(parts, "N" .. string.pack("<d", value))
	elseif kind == "string" then
		table.insert(parts, "S" .. string.pack("<s4", value))
	elseif kind == "table" then
		local count = 0
		for _ in value do
			count += 1
		end
		table.insert(parts, "M" .. string.pack("<I4", count))
		for name, item in value do
			write(name, parts, depth + 1)
			write(item, parts, depth + 1)
		end
	else
		error(`a {kind} can't be saved; save text, numbers, booleans and tables of them`, 0)
	end
end

local function encode(value: any): string
	local parts: { string } = {}
	write(value, parts, 0)
	return table.concat(parts)
end

local function read(text: string, at: number): (any, number)
	local kind = string.sub(text, at, at)
	if kind == "T" or kind == "F" then
		return kind == "T", at + 1
	elseif kind == "N" then
		return unpack("<d", text, at + 1)
	elseif kind == "S" then
		return unpack("<s4", text, at + 1)
	elseif kind ~= "M" then
		error("a saved value is damaged", 0)
	end
	local count, place = unpack("<I4", text, at + 1)
	local made = {}
	for _ = 1, count do
		local name, item
		name, place = read(text, place)
		item, place = read(text, place)
		made[name] = item
	end
	return table.freeze(made), place
end

function saved.restore(text: string)
	local at = 1
	while at <= #text do
		local name, value
		name, value, at = unpack("<s4s4", text, at)
		local succeeded, known = pcall(read, value, 1)
		if succeeded then
			stored[name] = known
		end
	end
end

function saved.take(): string
	local parts: { string } = {}
	for name in changed do
		table.insert(parts, string.pack("<s4s4", name, encode(stored[name])))
	end
	table.clear(changed)
	return table.concat(parts)
end

function saved.saved(name: string, initial: any): any
	if type(name) ~= "string" or name == "" then
		error("a saved value needs a name", 2)
	end
	local known = states[name]
	if known then
		return known
	end
	local before = stored[name]
	local keeps = type(before) == type(initial)
	local state = reactive.state(if keeps then before else initial)
	local part = reactive.part(function()
		return state.value
	end, function(value)
		if type(value) ~= type(initial) then
			error(`'{name}' holds a {type(initial)}, not a {type(value)}`, 3)
		end
		encode(value)
		if state.value ~= value then
			state.value = value
			stored[name] = value
			changed[name] = true
		end
	end)
	states[name] = part
	return part
end

return saved
