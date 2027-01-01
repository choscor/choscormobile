--!strict

local controls = require("@choscormobile/controls") :: any
local motion = require("@choscormobile/motion")
local reactive = require("@choscormobile/reactive")
local task = require("@choscormobile/task")
local view = require("@choscormobile/view")

type Keyframe = { at: number, value: number, curve: any }
type Stop = { at: number, value: number, jumps: boolean, ease: ((number) -> number)? }
type Tracks = { [string]: { Stop } }

local steps = {}
local component = view.component

local function usual(_: any): any
	return "default"
end

local Phases = component(function(props: any)
	local index = reactive.state(1)
	local first = true
	local function go(to: number)
		local sound = motion.read(props.choose(props.phases[to]))
		motion.animate(sound, function()
			index.value = to
		end)
		task.wait(motion.lasts(sound))
	end
	return function()
		local phase = props.phases[math.min(index.value, #props.phases)]
		return controls.Group({ props.draw(phase) }):task(function()
			local endless = props.when == nil
			if first and not endless then
				first = false
				return
			end
			repeat
				for to = 2, #props.phases do
					go(to)
				end
				go(1)
			until not endless
		end, props.when)
	end
end)

function steps.Phases(phases: { any }, draw: (any) -> any, options: any): any
	if type(phases) ~= "table" or #phases < 2 or type(draw) ~= "function" then
		error("Phases needs at least two phases and a function that draws one", 2)
	end
	local chosen = options or {}
	return Phases({ phases = phases, draw = draw, when = chosen.when, choose = chosen.curve or usual })
end

local EFFECTS: { [string]: { any } } = {
	bounce = { 1, 1.3, 0.9 },
	pulse = { 1, 0.3 },
	wiggle = { 0, 12, -12 },
	spin = { 0, 360 },
}

function view.modifiers.iconEffect(self, name, when)
	local phases = EFFECTS[name :: string]
	if not phases then
		error(`there is no icon effect '{name}'`, 2)
	end
	return steps.Phases(phases, function(phase)
		local made = view.new("Stack", { self })
		if name == "pulse" then
			return made:opacity(phase)
		elseif name == "bounce" then
			return made:scale(phase)
		end
		return made:rotation(phase)
	end, {
		when = when,
		curve = function(phase)
			if name == "spin" then
				return if phase == 0 then { curve = "linear", duration = 0.001 } else { curve = "linear", duration = 1 }
			end
			return { curve = "easeInOut", duration = if name == "pulse" then 0.7 else 0.15 }
		end,
	})
end

local function readTracks(tracks: { [string]: { Keyframe } }): (Tracks, number)
	local read: Tracks = {}
	local lasts = 0
	for name, frames in tracks do
		local stops: { Stop } = {}
		local before = -1
		for index, frame in frames do
			if type(frame.at) ~= "number" or type(frame.value) ~= "number" or frame.at <= before or frame.at < 0 then
				error(`the keyframes of '{name}' need a value and a time, each later than the one before`, 3)
			end
			local jumps = frame.curve == "jump"
			local length = math.max(frame.at - math.max(before, 0), 0.001)
			stops[index] = {
				at = frame.at,
				value = frame.value,
				jumps = jumps,
				ease = if frame.curve == nil or jumps then nil else motion.easing(motion.read(frame.curve), length),
			}
			before = frame.at
		end
		if #stops == 0 then
			error(`'{name}' has no keyframes`, 3)
		end
		read[name] = stops
		lasts = math.max(lasts, before)
	end
	return read, lasts
end

local function slope(stops: { Stop }, index: number): number
	local before, after = stops[index - 1], stops[index + 1]
	return if before and after then (after.value - before.value) / (after.at - before.at) else 0
end

local function valueAt(stops: { Stop }, seconds: number): number
	local index = 1
	while index <= #stops and stops[index].at <= seconds do
		index += 1
	end
	local from, to = stops[index - 1], stops[index]
	if not from then
		return to.value
	elseif not to or to.jumps then
		return from.value
	end
	local length = to.at - from.at
	local along = (seconds - from.at) / length
	local ease = to.ease
	if ease then
		return from.value + (to.value - from.value) * ease(along)
	end
	local square, cube = along * along, along * along * along
	return (2 * cube - 3 * square + 1) * from.value
		+ (cube - 2 * square + along) * length * slope(stops, index - 1)
		+ (3 * square - 2 * cube) * to.value
		+ (cube - square) * length * slope(stops, index)
end

local function valuesAt(tracks: Tracks, seconds: number): { [string]: number }
	local values = {}
	for name, stops in tracks do
		values[name] = valueAt(stops, seconds)
	end
	return values
end

function steps.valuesAt(tracks: { [string]: { Keyframe } }, seconds: number): { [string]: number }
	return valuesAt(readTracks(tracks), seconds)
end

local Keyframes = component(function(props: any)
	local elapsed = reactive.state(if props.when == nil then 0 else props.lasts)
	local first = true
	return function()
		return controls.Group({ props.draw(valuesAt(props.tracks, elapsed.value)) }):task(function()
			if first and props.when ~= nil then
				first = false
				return
			end
			repeat
				local start = task.clock
				elapsed.value = 0
				repeat
					task.wait(0)
					elapsed.value = math.min((task.clock - start) / 1000, props.lasts)
				until elapsed.value >= props.lasts
			until not props.repeats
		end, props.when)
	end
end)

function steps.Keyframes(tracks: { [string]: { Keyframe } }, draw: (any) -> any, options: any): any
	if type(tracks) ~= "table" or type(draw) ~= "function" then
		error("Keyframes needs tracks and a function that draws their values", 2)
	end
	local chosen = options or {}
	local read, lasts = readTracks(tracks)
	return Keyframes({
		tracks = read,
		lasts = lasts,
		draw = draw,
		when = chosen.when,
		repeats = if chosen.repeats == nil then chosen.when == nil else chosen.repeats,
	})
end

return steps
