--!strict

local reactive = require("@choscormobile/reactive")
local task = require("@choscormobile/task")

local env = {}

local ROOMY_WIDTH = 600
local ROOMY_HEIGHT = 480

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
	locale = reactive.state("en"),
	calendar = reactive.state("gregorian"),
	widthClass = reactive.state("compact"),
	heightClass = reactive.state("regular"),
	orientation = reactive.state("portrait"),
}

for _, name in
	{
		"reduceMotion",
		"reduceTransparency",
		"boldText",
		"moreContrast",
		"differentiateWithoutColor",
		"showBorders",
		"reduceFlashing",
		"invertColors",
		"stillPictures",
		"screenReader",
		"switchControl",
		"lowPower",
		"dimmed",
		"screenCaptured",
		"telex",
	}
do
	values[name] = reactive.state(false)
end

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
		if value == "true" or value == "false" then
			values[name].value = value == "true"
		else
			values[name].value = tonumber(value) or value
		end
	end
	local width, height = values.width.value, values.height.value
	values.widthClass.value = if width < ROOMY_WIDTH then "compact" else "regular"
	values.heightClass.value = if height < ROOMY_HEIGHT then "compact" else "regular"
	values.orientation.value = if width > height then "landscape" else "portrait"
end

return env
