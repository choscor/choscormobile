--!strict

local reactive = require("@choscormobile/reactive")

local env = {}

local values: { [string]: any } = {
	theme = reactive.state("light"),
	width = reactive.state(0),
	height = reactive.state(0),
	scale = reactive.state(1),
	textSize = reactive.state(1),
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

function env.update(text: string)
	for name, value in string.gmatch(text, "(%w+)=(%S+)") do
		values[name].value = tonumber(value) or value
	end
end

return env
