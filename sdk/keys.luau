--!strict

local task = require("@choscormobile/task")
local view = require("@choscormobile/view")

local keys = {}
local component, modifiers = view.component, view.modifiers

type Listener = { combination: string?, action: any }

local ORDER = { "ctrl", "alt", "shift", "meta" }
local listeners: { Listener } = {}

local function normal(combination: string): string
	local held: { [string]: true } = {}
	local last: string = ""
	for part in string.gmatch(string.lower(combination), "[^%+%s]+") do
		if table.find(ORDER, part) then
			held[part] = true
		elseif last ~= "" then
			error(`'{combination}' has more than one key`, 3)
		else
			last = part
		end
	end
	if last == "" then
		error(`'{combination}' has no key, such as 'ctrl+s'`, 3)
	end
	local parts: { string } = {}
	for _, name in ORDER do
		if held[name] then
			table.insert(parts, name)
		end
	end
	table.insert(parts, last)
	return table.concat(parts, "+")
end

function keys.pressed(name: string): boolean
	for index = #listeners, 1, -1 do
		local listener = listeners[index]
		if listener.combination == nil then
			if listener.action(name) then
				return true
			end
		elseif listener.combination == name then
			task.run(listener.action, name)
			return true
		end
	end
	return false
end

local Listening = component(function(props)
	local mine: Listener = { combination = props.combination, action = props.action }
	return function()
		mine.combination, mine.action = props.combination, props.action
		return view.new("Stack", { props.view })
			:onAppear(function()
				table.insert(listeners, mine)
			end)
			:onDisappear(function()
				local index = table.find(listeners, mine)
				if index then
					table.remove(listeners, index)
				end
			end)
	end
end)

function modifiers.shortcut(self, combination, action)
	if type(combination) ~= "string" or type(action) ~= "function" then
		error("shortcut needs keys, such as 'ctrl+s', and a function", 2)
	end
	return Listening({ view = self, combination = normal(combination), action = action })
end

function modifiers.onKey(self, action)
	if type(action) ~= "function" then
		error("onKey needs a function that gets the key and returns true when it used it", 2)
	end
	return Listening({ view = self, combination = nil, action = action })
end

return keys
