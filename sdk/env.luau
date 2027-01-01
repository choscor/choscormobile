--!strict

local reactive = require("@choscormobile/reactive")
local task = require("@choscormobile/task")

local env = {}

local values: { [string]: any } = {
	theme = reactive.state("light"),
	width = reactive.state(0),
	height = reactive.state(0),
	scale = reactive.state(1),
	textSize = reactive.state(1),
	safeTop = reactive.state(0),
	safeBottom = reactive.state(0),
	safeLeading = reactive.state(0),
	safeTrailing = reactive.state(0),
	phase = reactive.state("active"),
}

env.values = setmetatable({}, {
	__index = function(_, name: string)
		local state = values[name]
		if not state then
			error(`the system has no value '{name}'`, 2)
		end
		return state.value
	end,
	__newindex = function()
		error("only the system can change these values", 2)
	end,
}) :: any

env.clock = { at = 0, zone = 0, since = 0 }

function env.update(text: string)
	for name, value in string.gmatch(text, "(%w+)=(%S+)") do
		if name == "clock" or name == "zone" then
			(env.clock :: any)[if name == "clock" then "at" else name] = tonumber(value) or 0
			env.clock.since = task.clock
			continue
		end
		values[name].value = tonumber(value) or value
	end
end

return env
