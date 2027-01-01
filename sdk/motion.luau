--!strict

local task = require("@choscormobile/task")

export type Curve = string | { curve: string?, duration: number?, bounce: number?, delay: number?, repeats: number?, reverses: boolean? }
type Sound = { points: { number }?, milliseconds: number, stiffness: number, damping: number, delay: number, repeats: number, reverses: boolean }

local motion = {}

local BEZIERS = {
	linear = { 0, 0, 1, 1 },
	ease = { 0.25, 0.1, 0.25, 1 },
	easeIn = { 0.42, 0, 1, 1 },
	easeOut = { 0, 0, 0.58, 1 },
	easeInOut = { 0.42, 0, 0.58, 1 },
}

local SPRINGS = {
	default = { duration = 0.5, bounce = 0 },
	spring = { duration = 0.5, bounce = 0 },
	smooth = { duration = 0.5, bounce = 0 },
	snappy = { duration = 0.4, bounce = 0.15 },
	bouncy = { duration = 0.5, bounce = 0.3 },
}

local USUAL_DURATION = 0.35

motion.pending = nil :: Sound?

function motion.read(curve: any): Sound
	if type(curve) == "table" and curve.milliseconds then
		return curve
	end
	local given: any = if type(curve) == "table" then curve else { curve = curve or "default" }
	local name = given.curve or "default"
	local points, spring = (BEZIERS :: any)[name], (SPRINGS :: any)[name]
	if not points and not spring then
		error(`there is no curve '{name}'`, 3)
	end
	local duration = given.duration or (if spring then spring.duration else USUAL_DURATION)
	if type(duration) ~= "number" or duration < 0.05 or duration > 10 then
		error("an animation lasts from 0.05 to 10 seconds", 3)
	end
	local bounce = math.clamp(given.bounce or (if spring then spring.bounce else 0), 0, 0.9)
	local delay, repeats = given.delay or 0, given.repeats or 0
	if type(delay) ~= "number" or delay < 0 or delay > 10 then
		error("an animation waits up to 10 seconds", 3)
	elseif type(repeats) ~= "number" or repeats < 0 then
		error("repeats is how many more times an animation runs", 3)
	end
	local turn = 2 * math.pi / duration
	return {
		points = points,
		milliseconds = math.round(duration * 1000),
		stiffness = turn * turn,
		damping = 2 * turn * (1 - bounce),
		delay = math.round(delay * 1000),
		repeats = math.min(math.floor(repeats), 0xFFFFFFFF),
		reverses = given.reverses or false,
	}
end

function motion.lasts(sound: Sound): number
	return (sound.delay + sound.milliseconds) / 1000
end

local function bezier(first: number, second: number, at: number): number
	local left = 1 - at
	return 3 * left * left * at * first + 3 * left * at * at * second + at * at * at
end

function motion.easing(sound: Sound, seconds: number): (number) -> number
	local points = sound.points
	if points then
		return function(time: number): number
			if time <= 0 then
				return 0
			end
			local low, high = 0, 1
			for _ = 1, 16 do
				local middle = (low + high) / 2
				if bezier(points[1], points[3], middle) < time then
					low = middle
				else
					high = middle
				end
			end
			return bezier(points[2], points[4], high)
		end
	end
	local speed = math.sqrt(sound.stiffness)
	local fade = sound.damping / 2
	local swing = math.sqrt(math.max(sound.stiffness - fade * fade, 0))
	return function(time: number): number
		local at = time * seconds
		local turned = if swing < 0.001 then 1 + speed * at else math.cos(swing * at) + fade / swing * math.sin(swing * at)
		return 1 - math.exp(-fade * at) * turned
	end
end

function motion.animate(curve: any, change: any, done: any)
	if type(curve) == "function" then
		curve, change, done = nil, curve, change
	end
	local sound = motion.read(curve)
	motion.pending = sound
	change()
	if done then
		task.start(function()
			task.wait(motion.lasts(sound))
			done()
		end)
	end
end

motion.quiet = false

function motion.withoutAnimation(change: () -> ())
	local before = motion.pending
	change()
	motion.pending = before
	motion.quiet = before == nil
end

function motion.take(): Sound?
	local pending = motion.pending
	motion.pending = nil
	return pending
end

return motion
