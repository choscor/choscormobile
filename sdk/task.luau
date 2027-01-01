--!strict

local reactive = require("@choscormobile/reactive")

type Sleeper = { thread: thread, wakes: number, order: number }

local task = {}
task.clock = 0

local SHORTEST_WAIT = 16
local MOST_SLEEPERS = 10_000

local sleepers: { [thread]: Sleeper } = {}
local sleeping = 0
local order = 0

local function forget(thread: thread)
	if sleepers[thread] then
		sleepers[thread] = nil
		sleeping -= 1
	end
end

local function resume(thread: thread, ...: any)
	local succeeded, wakes = coroutine.resume(thread, ...)
	if not succeeded then
		error(wakes, 0)
	end
	if coroutine.status(thread) ~= "suspended" then
		return
	end
	if type(wakes) ~= "number" then
		error("an action can only pause with ui.wait", 0)
	end
	if sleeping >= MOST_SLEEPERS then
		error("too many actions are waiting at once", 0)
	end
	order += 1
	sleeping += 1
	sleepers[thread] = { thread = thread, wakes = wakes, order = order }
end

function task.wait(seconds: number)
	if type(seconds) ~= "number" or seconds ~= seconds or seconds < 0 then
		error("wait needs a number of seconds", 2)
	end
	if reactive.reader() then
		error("a screen can't wait while it is being described; wait in an action or a task", 2)
	end
	coroutine.yield(task.clock + math.max(seconds * 1000, SHORTEST_WAIT))
end

function task.pause(begin: (thread) -> ()): ...any
	if reactive.reader() or not coroutine.isyieldable() then
		error("a screen can't wait for an answer while it is being described; ask in an action or a task", 3)
	end
	begin(coroutine.running())
	return coroutine.yield(math.huge)
end

function task.continue(thread: thread, ...: any)
	if sleepers[thread] then
		forget(thread)
		resume(thread, ...)
	end
end

function task.run(action: (...any) -> (), ...: any): thread
	local thread = coroutine.create(action)
	resume(thread, ...)
	return thread
end

function task.cancel(thread: thread)
	if coroutine.status(thread) == "suspended" then
		forget(thread)
		coroutine.close(thread)
	end
end

function task.start(action: () -> ()): { cancel: (any) -> () }
	if type(action) ~= "function" then
		error("a task needs a function", 2)
	end
	local thread = task.run(action)
	return {
		cancel = function()
			task.cancel(thread)
		end,
	}
end

function task.wake(elapsed: number)
	task.clock += elapsed
	local due: { Sleeper } = {}
	for _, sleeper in sleepers do
		if sleeper.wakes <= task.clock then
			table.insert(due, sleeper)
		end
	end
	table.sort(due, function(left: Sleeper, right: Sleeper)
		if left.wakes == right.wakes then
			return left.order < right.order
		end
		return left.wakes < right.wakes
	end)
	for _, sleeper in due do
		if sleepers[sleeper.thread] == sleeper then
			forget(sleeper.thread)
			resume(sleeper.thread)
		end
	end
end

function task.nextWake(): number?
	local soonest: number? = nil
	for _, sleeper in sleepers do
		soonest = math.min(soonest or sleeper.wakes, sleeper.wakes)
	end
	if soonest == math.huge then
		return nil
	end
	return soonest and math.ceil(math.max(soonest - task.clock, 0))
end

return task
