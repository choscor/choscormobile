--!strict

local controls = require("@choscormobile/controls") :: any
local dates = require("@choscormobile/dates")
local motion = require("@choscormobile/motion")
local reactive = require("@choscormobile/reactive")
local task = require("@choscormobile/task")
local view = require("@choscormobile/view")

local panels = {}
local styled = view.styled
local component = view.component
local FILL = { maxWidth = math.huge }
local text, icon, row, column = controls.Text, controls.Icon, controls.Row, controls.Column

local function labelled(label: any): any
	return if type(label) == "table" then label else text(label)
end

local disclosureKey, DisclosureStyle = styled("disclosure", function(parts)
	return column({
		row({ parts.label, controls.Spacer(), icon("forward"):rotation(if parts.open then 90 else 0) })
			:frame(FILL)
			:gap(8)
			:onTap(parts.toggle)
			:describe({ value = if parts.open then "open" else "closed" }),
		if parts.open then column(parts.children):frame(FILL):align("leading"):gap(12):transition("fade") else false,
	}):gap(12)
end)
panels.DisclosureStyle = DisclosureStyle

local Disclosure = component(function(props)
	local own = reactive.state(false)
	return function()
		local open = props.open or own
		return view.use(disclosureKey)({
			label = labelled(props.label),
			open = open.value,
			children = props.children,
			toggle = function()
				motion.animate("snappy", function()
					open.value = not open.value
				end)
			end,
		})
	end
end)

function panels.Disclosure(label: any, children: { any }, open: any): any
	return Disclosure({ label = label, children = children, open = open or false })
end

local valueKey, ValueStyle = styled("value", function(parts)
	return row({ parts.label, controls.Spacer(), parts.value }):gap(8)
end)
panels.ValueStyle = ValueStyle

local Value = component(function(props)
	return function()
		return view.use(valueKey)({ label = labelled(props.label), value = labelled(props.value) })
	end
end)

function panels.Value(label: any, value: any): any
	return Value({ label = label, value = value })
end

local boxKey, BoxStyle = styled("box", function(parts)
	return column({ parts.title, column(parts.children):frame(FILL):align("leading"):gap(12) })
		:align("leading")
		:gap(8)
		:padding(12)
		:border("separator")
end)
panels.BoxStyle = BoxStyle

local Box = component(function(props)
	return function()
		return view.use(boxKey)({ title = props.title and labelled(props.title), children = props.children })
	end
end)

function panels.Box(title: any, children: { any }): any
	return Box({ title = title, children = children })
end

local noticeKey, NoticeStyle = styled("notice", function(parts)
	local lines = { parts.icon and parts.icon:font(40), parts.title:font("heading"), parts.message }
	for index, action in parts.actions do
		lines[index + 3] = action
	end
	return column(lines):gap(12):padding(24):textAlign("center"):frame({ maxWidth = math.huge, maxHeight = math.huge })
end)
panels.NoticeStyle = NoticeStyle

local Notice = component(function(props)
	return function()
		local options = props.options
		return view.use(noticeKey)({
			icon = options.icon and icon(options.icon),
			title = text(props.title),
			message = options.message and text(options.message),
			actions = options.actions or {},
		})
	end
end)

function panels.Notice(title: string, options: any): any
	return Notice({ title = title, options = options or {} })
end

local gaugeKey, GaugeStyle = styled("gauge", function(parts)
	return column({
		row({ parts.label, controls.Spacer(), parts.value }),
		row({
			controls.Stack({}):grow(parts.fraction):height(4):background("text"),
			controls.Stack({}):grow(1 - parts.fraction):height(4):background("separator"),
		}),
	}):gap(8)
end)
panels.GaugeStyle = GaugeStyle

local Gauge = component(function(props)
	return function()
		return view.use(gaugeKey)({
			label = labelled(props.label),
			value = text(props.shown),
			fraction = props.fraction,
		})
	end
end)

function panels.Gauge(label: any, value: number, options: any): any
	local given = options or {}
	local low, high = given.min or 0, given.max or 1
	if high <= low then
		error("max must be larger than min", 2)
	end
	return Gauge({
		label = label,
		shown = given.shown or value,
		fraction = math.clamp((value - low) / (high - low), 0, 1),
	})
end

local Timeline = component(function(props)
	local now = reactive.state(dates.now())
	return function()
		return controls.Group({ props.draw(now.value) }):task(function()
			while true do
				task.wait(props.every)
				now.value = dates.now()
			end
		end, props.every)
	end
end)

function panels.Timeline(every: number, draw: (any) -> any): any
	if type(every) ~= "number" or every <= 0 or type(draw) ~= "function" then
		error("Timeline needs a number of seconds and a function that gets the time", 2)
	end
	return Timeline({ every = every, draw = draw })
end

local dateKey, DatePickerStyle = styled("date picker", function(parts)
	local cells = {}
	for index, name in { "M", "T", "W", "T", "F", "S", "S" } do
		cells[index] = text(name):font("caption"):frame(FILL):describe({ hidden = true })
	end
	for _ = 1, parts.skipped do
		cells[#cells + 1] = controls.Stack({}):height(40)
	end
	for _, day in parts.days do
		local number = text(day.day):opacity(if day.disabled then 0.3 else 1):bold(day.today)
		local cell = controls.Stack({ number }):frame(FILL):height(40):onTap(day.choose):disabled(day.disabled):describe({ chosen = day.chosen })
		cells[#cells + 1] = if day.chosen then cell:border("text") else cell
	end
	return column({
		row({
			controls.Button(icon("back"), parts.before):describe({ label = "Earlier month" }),
			controls.Spacer(),
			text(dates.formatDate(parts.month, "MMMM yyyy")):bold(),
			controls.Spacer(),
			controls.Button(icon("forward"), parts.after):describe({ label = "Later month" }),
		}):frame(FILL),
		controls.Grid(7, cells),
		parts.time and row({ parts.time.hour, parts.time.minute }):gap(24),
	}):gap(12)
end)
panels.DatePickerStyle = DatePickerStyle

local function startOf(date: any): any
	return dates.date({ year = date.year, month = date.month, day = 1 })
end

local DatePicker = component(function(props)
	local month = reactive.state(startOf(props.value.value))
	return function()
		local value, options = props.value, props.options
		local chosen, shown = value.value, month.value
		local now = dates.now()
		local function choose(change: any)
			local made: any = table.clone(chosen)
			for name, part in change do
				made[name] = part
			end
			value.value = dates.date(made)
		end
		local function isOutside(day: number): boolean
			local from = dates.date({ year = shown.year, month = shown.month, day = day })
			local to = dates.add(from, { days = 1, seconds = -1 })
			return (options.from and dates.between(options.from, to) < 0)
				or (options.to and dates.between(from, options.to) < 0)
				or false
		end
		local days = {}
		for day = 1, dates.daysIn(shown.year, shown.month) do
			local function isOn(date: any): boolean
				return date.year == shown.year and date.month == shown.month and date.day == day
			end
			days[day] = {
				day = day,
				chosen = isOn(chosen),
				today = isOn(now),
				disabled = isOutside(day),
				choose = function()
					choose({ year = shown.year, month = shown.month, day = day })
				end,
			}
		end
		local function turn(by: number)
			return function()
				month.value = dates.add(shown, { months = by })
			end
		end
		local function dial(name: string, most: number, step: number): any
			local part = reactive.part(function()
				return (chosen :: any)[name]
			end, function(number)
				choose({ [name] = number })
			end)
			local label = string.format("%02d", (chosen :: any)[name])
			return controls.Stepper(label, part, { min = 0, max = most, step = step })
		end
		return view.use(dateKey)({
			month = shown,
			skipped = dates.weekday(shown) - 1,
			days = days,
			before = turn(-1),
			after = turn(1),
			time = options.time and { hour = dial("hour", 23, 1), minute = dial("minute", 59, options.minuteStep or 1) },
		})
	end
end)

function panels.DatePicker(value: any, options: any): any
	return DatePicker({ value = value, options = options or {} })
end

return panels
