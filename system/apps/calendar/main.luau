--!strict
local look = require("./shared/look")
local plans = require("./plans")
local say = require("./shared/words")
local upcoming = require("./upcoming")
local ui = require("@choscormobile/ui")

type Plan = plans.Plan

local TINT: ui.Color = { light = "#B4472F", dark = "#F29A85" }
local LENGTHS = { 15, 30, 60, 120, 240 }
local FIRST_YEAR, LAST_YEAR = 1900, 2200

local function startOfMonth(date: ui.Date): ui.Date
	return ui.date({ year = date.year, month = date.month, day = 1 })
end

local function isSameDay(left: ui.Date, right: ui.Date): boolean
	return left.year == right.year and left.month == right.month and left.day == right.day
end

local function lengthName(minutes: number): string
	if minutes < 60 then
		return say({ en = `{minutes} min`, vi = `{minutes} phút` })
	end
	return say({ en = `{minutes // 60} h`, vi = `{minutes // 60} giờ` })
end

local function time(plan: Plan): string
	if plan.wholeDay then
		return say({ en = "All day", vi = "Cả ngày" })
	end
	return `{ui.formatDate(plan.start, "HH:mm")} – {ui.formatDate(ui.add(plan.start, { minutes = plan.minutes }), "HH:mm")}`
end

return function()
	local chosen = ui.state(plans.midnight(ui.now()))
	local month = ui.state(startOfMonth(ui.now()))
	local editing = ui.state(false)
	local deleting = ui.state(false)
	local draft: ui.State<Plan> = ui.state(plans.empty)
	local editedKey: number? = nil

	local function part(name: "title" | "start" | "minutes" | "wholeDay" | "repeats" | "note"): any
		return ui.part(function(): any
			return (draft.value :: any)[name]
		end, function(value: any)
			local changed: any = table.clone(draft.value)
			changed[name] = value
			draft.value = table.freeze(changed)
		end)
	end

	local function show(day: ui.Date)
		chosen.value = plans.midnight(day)
		month.value = startOfMonth(day)
	end

	upcoming(TINT, function(day)
		editing.value = false
		show(day)
	end)

	local function turn(by: number)
		return function()
			local moved = ui.add(month.value, { months = by })
			if moved.year >= FIRST_YEAR and moved.year <= LAST_YEAR then
				month.value = moved
			end
		end
	end

	local function add()
		local now = ui.now()
		editedKey = nil
		local start = ui.add(chosen.value, { hours = math.min(now.hour + 1, 23) })
		draft.value = table.freeze({
			title = "",
			start = start,
			minutes = 60,
			wholeDay = false,
			repeats = "never" :: plans.Repeat,
			note = "",
		})
		editing.value = true
	end

	local function edit(key: number)
		editedKey = key
		draft.value = plans.get(key)
		editing.value = true
	end

	local function save()
		local start = draft.value.start
		local hasMoved = not editedKey or not isSameDay(plans.get(editedKey).start, start)
		plans.save(editedKey, draft.value)
		if hasMoved then
			show(start)
		end
		editing.value = false
	end

	local function cell(day: ui.Date, isBusy: boolean): ui.View
		local isChosen = isSameDay(day, chosen.value)
		local isToday = isSameDay(day, ui.now())
		return ui.Column({
			ui.Stack({ ui.Text(day.day):bold(isToday) })
				:width(34)
				:height(34)
				:color(if isChosen then look.onTint elseif isToday then "accent" else "text")
				:background(if isChosen then "accent" else "clear")
				:corner(17),
			ui.Circle():fill(if isBusy then "accent" else "clear"):width(5):height(5),
		})
			:gap(2)
			:height(44)
			:frame({ maxWidth = math.huge })
			:onTap(function()
				chosen.value = day
			end)
			:describe({
				label = ui.formatDate(day, "dddd d MMMM"),
				value = if isBusy then say({ en = "has events", vi = "có sự kiện" }) else nil,
				role = "button",
				chosen = isChosen,
			})
	end

	local function grid(): ui.View
		local first = month.value
		local busy = plans.busyDays(first)
		local cells = look.weekdays()
		for _ = 2, ui.weekday(first) do
			table.insert(cells, ui.Stack({}):height(44))
		end
		for number = 1, ui.daysIn(first.year, first.month) do
			table.insert(cells, cell(ui.add(first, { days = number - 1 }), busy[number] == true))
		end
		return ui.Column({
			look.monthHead(first, turn(-1), turn(1)),
			ui.Grid(7, cells),
		}):padding({ leading = 12, trailing = 12 })
	end

	local function row(entry: plans.Entry): ui.View
		local plan = entry.plan
		return look.row(ui.Row({
			ui.Capsule():fill("accent"):width(4):height(36),
			ui.Column({
				ui.Text(plan.title):lineLimit(2),
				ui.Text(time(plan)):font("footnote"):color("secondary"),
			})
				:align("leading")
				:gap(2),
			ui.Spacer(),
			if plan.repeats ~= "never" then ui.Icon("refresh"):font(16):color("secondary") else false,
		})
			:gap(12)
			:frame({ maxWidth = math.huge, align = "leading" }))
			:onTap(function()
				edit(entry.key)
			end)
			:describe({ role = "button" })
	end

	local function day(): ui.View
		local rows: { ui.Child } = {}
		for index, entry in plans.on(chosen.value) do
			rows[index] = row(entry):id(entry.key)
		end
		if #rows == 0 then
			rows[1] = look.row(ui.Text(say({ en = "Nothing planned", vi = "Không có sự kiện" })):color("secondary")):id("nothing")
		end
		return ui.Section({ title = ui.formatDate(chosen.value, "dddd, d MMMM") }, rows):style(look.Rows)
	end

	local function home(): ui.View
		return ui.Screen(say({ en = "Calendar", vi = "Lịch" }), {
			ui.Scroll("vertical", {
				grid(),
				ui.Stack({ day() }):padding({ leading = 16, trailing = 16, top = 12, bottom = 24 }),
			}),
		}):toolbar({
			{
				view = ui.Button(say({ en = "Today", vi = "Hôm nay" }), function()
					show(ui.now())
				end),
			},
			{
				view = ui.Button(ui.Icon("add"):font(26):padding(8), add)
					:describe({ label = say({ en = "New event", vi = "Sự kiện mới" }) }),
			},
		})
	end

	local function form(): ui.View
		local now = draft.value
		local lengths = {}
		for index, minutes in LENGTHS do
			lengths[index] = { label = lengthName(minutes), value = minutes }
		end
		return ui.Screen(
			if editedKey then say({ en = "Event", vi = "Sự kiện" }) else say({ en = "New event", vi = "Sự kiện mới" }),
			{
				ui.Form({
					ui.Section({}, {
						ui.TextField(say({ en = "Title", vi = "Tiêu đề" }), part("title")):capitals("sentences"),
						ui.Toggle(say({ en = "All day", vi = "Cả ngày" }), part("wholeDay")),
					}),
					ui.Section({ title = ui.formatDate(now.start, if now.wholeDay then "dddd, d MMMM yyyy" else "dddd, d MMMM yyyy, HH:mm") }, {
						ui.DatePicker(part("start"), { time = not now.wholeDay, minuteStep = 5 }),
						if now.wholeDay
							then false
							else ui.Picker(say({ en = "Length", vi = "Thời lượng" }), part("minutes"), lengths),
						ui.Picker(say({ en = "Repeat every", vi = "Lặp lại mỗi" }), part("repeats"), {
							{ label = say({ en = "Never", vi = "Không" }), value = "never" },
							{ label = say({ en = "Day", vi = "Ngày" }), value = "day" },
							{ label = say({ en = "Week", vi = "Tuần" }), value = "week" },
							{ label = say({ en = "Month", vi = "Tháng" }), value = "month" },
							{ label = say({ en = "Year", vi = "Năm" }), value = "year" },
						}),
					}),
					ui.Section({}, {
						ui.TextField(say({ en = "Note", vi = "Ghi chú" }), part("note"), { multiline = true }),
					}),
					if editedKey
						then ui.Section({}, {
							ui.Button(say({ en = "Delete event", vi = "Xóa sự kiện" }), function()
								deleting.value = true
							end, { role = "danger" }):style(look.Line),
						}):style(look.Rows)
						else false,
				}),
			}
		)
			:toolbar({
				{
					place = "leading",
					view = ui.Button(say({ en = "Cancel", vi = "Hủy" }), function()
						editing.value = false
					end),
				},
				{
					view = ui.Button(ui.Text(say({ en = "Save", vi = "Lưu" })):bold(), save)
						:disabled(string.match(now.title, "%S") == nil),
				},
			})
			:choices(deleting, {
				title = say({ en = "Delete this event?", vi = "Xóa sự kiện này?" }),
				message = if now.repeats ~= "never"
					then say({ en = "Every repeat of it goes too.", vi = "Mọi lần lặp lại cũng sẽ bị xóa." })
					else nil,
				actions = {
					{
						label = say({ en = "Delete", vi = "Xóa" }),
						role = "danger",
						run = function()
							local key = editedKey
							editing.value = false
							if key then
								plans.remove(key)
							end
						end,
					},
				},
			})
	end

	return function()
		return look.app(ui.Stack({ home() }):cover(editing, form), TINT)
	end
end
