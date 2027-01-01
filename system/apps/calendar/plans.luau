--!strict
local slots = require("./shared/slots")
local ui = require("@choscormobile/ui")

export type Repeat = "never" | "day" | "week" | "month" | "year"
export type Plan = {
	read title: string,
	read start: ui.Date,
	read minutes: number,
	read wholeDay: boolean,
	read repeats: Repeat,
	read note: string,
}
export type Entry = { read key: number, read plan: Plan }

local DAY = 86400
local plans = {}

plans.empty = table.freeze({
	title = "",
	start = ui.date({ year = 2000, month = 1, day = 1 }),
	minutes = 60,
	wholeDay = false,
	repeats = "never" :: Repeat,
	note = "",
}) :: Plan

local stored = slots("plan", plans.empty)

plans.get = stored.get
plans.remove = stored.remove

function plans.save(key: number?, plan: Plan)
	if key then
		stored.set(key, plan)
	else
		stored.add(plan)
	end
end

function plans.midnight(date: ui.Date): ui.Date
	return ui.date({ year = date.year, month = date.month, day = date.day })
end

local function falls(plan: Plan, day: ui.Date): boolean
	local first = plans.midnight(plan.start)
	local days = ui.between(first, day) // DAY
	if days <= 0 or plan.repeats == "never" then
		return days == 0
	elseif plan.repeats == "week" then
		return days % 7 == 0
	elseif plan.repeats == "month" then
		return first.day == day.day
	elseif plan.repeats == "year" then
		return first.day == day.day and first.month == day.month
	end
	return true
end
plans.falls = falls

function plans.on(day: ui.Date): { Entry }
	local found: { Entry } = {}
	for _, key in stored.keys() do
		local plan = stored.get(key)
		if falls(plan, day) then
			table.insert(found, { key = key, plan = plan })
		end
	end
	table.sort(found, function(left: Entry, right: Entry): boolean
		if left.plan.wholeDay ~= right.plan.wholeDay then
			return left.plan.wholeDay
		end
		local before = left.plan.start.hour * 60 + left.plan.start.minute
		local after = right.plan.start.hour * 60 + right.plan.start.minute
		return if before == after then left.key < right.key else before < after
	end)
	return found
end

function plans.busyDays(month: ui.Date): { [number]: true }
	local busy: { [number]: true } = {}
	for _, key in stored.keys() do
		local plan = stored.get(key)
		for number = 1, ui.daysIn(month.year, month.month) do
			if not busy[number] and falls(plan, ui.date({ year = month.year, month = month.month, day = number })) then
				busy[number] = true
			end
		end
	end
	return busy
end

return table.freeze(plans)
