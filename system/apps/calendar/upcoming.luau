--!strict
local plans = require("./plans")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

type Coming = { read plan: plans.Plan, read starts: ui.Date, read ends: ui.Date }

local DAYS_TOLD = 14
local MOST_ENTRIES = 16
local ROWS = { small = 1, medium = 3 }

local function coming(now: ui.Date): { Coming }
	local found: { Coming } = {}
	local today = plans.midnight(now)
	for ahead = -1, DAYS_TOLD * 2 do
		local day = ui.add(today, { days = ahead })
		for _, entry in plans.on(day) do
			local plan = entry.plan
			local starts = if plan.wholeDay
				then day
				else ui.add(day, { hours = plan.start.hour, minutes = plan.start.minute })
			local ends = if plan.wholeDay then ui.add(day, { days = 1 }) else ui.add(starts, { minutes = plan.minutes })
			if ui.between(now, ends) > 0 then
				table.insert(found, { plan = plan, starts = starts, ends = ends })
			end
		end
	end
	return found
end

local function row(item: Coming, tint: ui.Color): ui.View
	local when = ui.formatDate(item.starts, if item.plan.wholeDay then "ddd d MMM" else "ddd d MMM, HH:mm")
	return ui.Row({
		ui.Capsule():fill(tint):width(4):height(36),
		ui.Column({
			ui.Text(item.plan.title):bold():lineLimit(1),
			ui.Text(when):font("footnote"):color("secondary"):lineLimit(1),
		})
			:align("leading")
			:gap(2),
		ui.Spacer(),
	}):gap(10)
end

local function card(items: { Coming }, most: number, tint: ui.Color): ui.View
	local rows: { ui.Child } = {}
	for index, item in items do
		if index <= most then
			rows[index] = row(item, tint)
		end
	end
	if #rows == 0 then
		rows[1] = ui.Text(say({ en = "Nothing in the next two weeks", vi = "Hai tuần tới không có sự kiện" })):color("secondary")
	end
	return ui.Column(rows)
		:align("leading")
		:gap(10)
		:padding(14)
		:frame({ maxWidth = math.huge, maxHeight = math.huge, align = "topLeading" })
		:background("surface")
end

local function link(day: ui.Date): string
	return `{day.year}-{day.month}-{day.day}`
end

return function(tint: ui.Color, show: (ui.Date) -> ())
	ui.widget("next", {
		title = say({ en = "Next events", vi = "Sự kiện sắp tới" }),
		about = say({ en = "What comes next in your calendar", vi = "Những việc sắp tới trong lịch của bạn" }),
		sizes = { "small", "medium" },
		views = function(size)
			local now = ui.now()
			local all = coming(now)
			local changes = { now }
			for _, item in all do
				if ui.between(ui.add(now, { days = DAYS_TOLD }), item.ends) <= 0 then
					table.insert(changes, item.ends)
				end
			end
			table.sort(changes, function(left: ui.Date, right: ui.Date): boolean
				return ui.between(left, right) > 0
			end)
			local entries = {}
			for index, at in changes do
				if index > MOST_ENTRIES then
					break
				end
				local left: { Coming } = {}
				for _, item in all do
					if ui.between(at, item.ends) > 0 then
						table.insert(left, item)
					end
				end
				table.insert(entries, {
					at = at,
					view = card(left, if size == "small" then ROWS.small else ROWS.medium, tint),
					link = link(if left[1] then left[1].starts else at),
				})
			end
			return entries
		end,
	})

	ui.onLink(function(text)
		local year, month, day = string.match(text, "^(%d+)-(%d+)-(%d+)$")
		if year then
			show(ui.date({ year = tonumber(year) or 1, month = tonumber(month) or 1, day = tonumber(day) or 1 }))
		end
	end)
end
