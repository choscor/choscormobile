--!strict

local controls = require("@choscormobile/controls") :: any
local dates = require("@choscormobile/dates")
local env = require("@choscormobile/env")
local panels = require("@choscormobile/panels") :: any
local reactive = require("@choscormobile/reactive")
local system = require("@choscormobile/system") :: any
local view = require("@choscormobile/view")
local words = require("@choscormobile/words")

local more = {}
local component, styled = view.component, view.styled
local text, row, column, stack = controls.Text, controls.Row, controls.Column, controls.Stack
local FILL = { maxWidth = math.huge }
local WHOLE = { maxWidth = math.huge, maxHeight = math.huge }

local brush = {}
brush.__index = brush

function brush.path(self: any, draw: (any) -> ()): any
	local shape = controls.Path(self.size, draw):frame(self.size)
	table.insert(self.layers, shape)
	return shape
end

function brush.fill(self: any, draw: (any) -> (), paint: any): any
	return self:path(draw):fill(paint)
end

function brush.stroke(self: any, draw: (any) -> (), paint: any, stroke: any): any
	return self:path(draw):stroke(paint, stroke)
end

function brush.place(self: any, part: any, x: number, y: number): any
	local placed = part:position(x, y)
	table.insert(self.layers, placed)
	return part
end

function more.Canvas(draw: (any, any) -> ()): any
	if type(draw) ~= "function" then
		error("Canvas needs a function that gets a brush and a size", 2)
	end
	return controls.Measured(function(size: any)
		local held = setmetatable({ size = size, layers = {} }, brush)
		draw(held, size)
		return stack(held.layers):frame(size):align("topLeading")
	end)
end

local function hexOf(hue: number, strength: number, light: number): string
	local function part(shift: number): number
		local place = (shift + hue / 60) % 6
		return math.round((light - light * strength * math.clamp(math.min(place, 4 - place), 0, 1)) * 255)
	end
	return string.format("#%02X%02X%02X", part(5), part(3), part(1))
end

local function parts(color: any): (number, number, number)
	local hex = if type(color) == "table" then color.hex else nil
	if type(hex) ~= "string" then
		return 160, 0.9, 0.5
	end
	local function read(at: number): number
		return (tonumber(string.sub(hex, at, at + 1), 16) or 0) / 255
	end
	local red, green, blue = read(2), read(4), read(6)
	local most, least = math.max(red, green, blue), math.min(red, green, blue)
	local range = most - least
	local hue = 0
	if range > 0 then
		hue = if most == red
			then (green - blue) / range % 6
			elseif most == green then (blue - red) / range + 2
			else (red - green) / range + 4
	end
	return hue * 60, if most > 0 then range / most else 0, most
end

local colorKey, ColorPickerStyle = styled("color picker", function(given)
	return controls
		.Button(row({ given.label, controls.Spacer(), stack({}):width(28):height(28):background(given.color):border("separator") }):gap(8), function()
			given.open.value = true
		end)
		:sheet(given.open, function()
			local lines = { stack({}):frame(FILL):height(48):background(given.color):border("separator") }
			for index, dial in given.dials do
				lines[index + 1] = column({ text(dial.name):font("footnote"):describe({ hidden = true }), dial.slider }):align("leading"):gap(4)
			end
			return column(lines):gap(16)
		end)
end)
more.ColorPickerStyle = ColorPickerStyle

local ColorPicker = component(function(props)
	local open = reactive.state(false)
	local hue, strength, light = parts(props.color.value)
	local chosen = reactive.state(table.freeze({ hue, strength, light }))
	return function()
		local names = { words("Color"), words("Strength"), words("Brightness") }
		local dials = {}
		for index, name in names do
			local most = if index == 1 then 359 else 1
			local value = reactive.part(function()
				return chosen.value[index]
			end, function(part: number)
				local after = table.clone(chosen.value)
				after[index] = part
				chosen.value = table.freeze(after)
				props.color.value = { hex = hexOf(after[1], after[2], after[3]) }
			end)
			dials[index] = { name = name, slider = controls.Slider(value, { max = most, label = name }) }
		end
		return view.use(colorKey)({ label = controls.labelled(props.label), color = props.color.value, open = open, dials = dials })
	end
end)

function more.ColorPicker(label: any, color: any): any
	return ColorPicker({ label = label, color = color })
end

local function spell(count: number, unit: string, isPast: boolean): string
	if env.values.locale == "vi" then
		return if isPast then `{count} {words(unit)} trước` else `{count} {words(unit)} nữa`
	end
	local amount = `{count} {unit}{if count == 1 then "" else "s"}`
	return if isPast then `{amount} ago` else `in {amount}`
end

local UNITS = { { "year", 365 * 86400 }, { "month", 30 * 86400 }, { "day", 86400 }, { "hour", 3600 }, { "minute", 60 } } :: { { any } }

local function relative(now: any, date: any): string
	local seconds = dates.between(now, date)
	for _, unit in UNITS do
		local count = math.abs(seconds) // unit[2]
		if count >= 1 then
			return spell(count, unit[1], seconds < 0)
		end
	end
	return words("now")
end

local function timer(now: any, date: any): string
	local seconds = math.abs(dates.between(now, date))
	local hours, minutes = seconds // 3600, seconds // 60 % 60
	local front = if hours > 0 then string.format("%d:%02d", hours, minutes) else tostring(minutes)
	return string.format("%s:%02d", front, seconds % 60)
end

local DATE_STYLES: { [string]: { every: number, write: (any, any) -> string } } = {
	date = {
		every = 3600,
		write = function(_, date)
			return dates.formatDate(date)
		end,
	},
	time = {
		every = 3600,
		write = function(_, date)
			return dates.formatDate(date, "HH:mm")
		end,
	},
	relative = { every = 15, write = relative },
	timer = { every = 1, write = timer },
}

function more.DateText(date: any, style: string?): any
	local chosen = DATE_STYLES[style or "date"]
	if not chosen then
		error(`there is no date text '{style}'`, 2)
	end
	return panels.Timeline(chosen.every, function(now)
		return text(chosen.write(now, date)):evenDigits()
	end)
end

local done: { any }, undone: { any } = {}, {}
local version = reactive.state(0)
local filling: { any }? = nil
local undo = {}

function undo.add(name: string, action: () -> ())
	if type(action) ~= "function" then
		error("undo needs a name and a function that takes the change back", 2)
	end
	table.insert(filling or done, { name = name, action = action })
	if not filling then
		table.clear(undone)
	end
	version.value += 1
end

local function step(from: { any }, to: { any })
	local last = table.remove(from)
	if last then
		filling = to
		local succeeded, problem = pcall(last.action)
		filling = nil
		version.value += 1
		if not succeeded then
			error(problem, 0)
		end
	end
end

function undo.undo()
	step(done, undone)
end

function undo.redo()
	step(undone, done)
end

local function top(changes: { any }): string?
	local _ = version.value
	local last = changes[#changes]
	return last and last.name
end

function undo.next(): string?
	return top(done)
end

function undo.nextRedo(): string?
	return top(undone)
end

function undo.clear()
	table.clear(done)
	table.clear(undone)
	version.value += 1
end
more.undo = table.freeze(undo)

local HANDLE = 16

local splitKey, SplitStyle = styled("split", function(given)
	local isRow = given.axis == "horizontal"
	local line = if isRow then stack({}):width(1):frame({ maxHeight = math.huge }) else stack({}):height(1):frame(FILL)
	return stack({ line:background("separator") })
end)
more.SplitStyle = SplitStyle

local Split = component(function(props)
	local own = reactive.state(0.5)
	local from = 0.5
	return function()
		local isRow = props.axis == "horizontal"
		local share: any = props.share or own
		return controls.Measured(function(size: any)
			local whole: number = (if isRow then size.width else size.height) - HANDLE
			local first: number = math.round(whole * math.clamp(share.value, 0, 1))
			local handle = stack({ view.use(splitKey)({ axis = props.axis }) })
				:onDrag(function(drag, ended)
					local moved = if isRow then drag.moved.x else drag.moved.y
					if moved == 0 and not ended then
						from = share.value
					end
					share.value = math.clamp(from + (moved :: number) / whole, props.least, 1 - props.least)
				end, props.axis)
				:describe({ role = "slider", label = words("Divider"), value = `{math.round(share.value * 100)}%` })
				:onAdjust(function(up)
					share.value = math.clamp(share.value + (if up then 0.1 else -0.1), props.least, 1 - props.least)
				end)
			local one, two = stack({ props.first }):clip(), stack({ props.second }):clip()
			if isRow then
				return row({ one:width(first):frame({ maxHeight = math.huge }), handle:width(HANDLE), two:width(whole - first):frame({ maxHeight = math.huge }) })
			end
			return column({ one:height(first):frame(FILL), handle:height(HANDLE), two:height(whole - first):frame(FILL) })
		end)
	end
end)

function more.Split(axis: string, children: { any }, options: any): any
	if (axis ~= "horizontal" and axis ~= "vertical") or #children ~= 2 then
		error("Split needs 'horizontal' or 'vertical', and two views", 2)
	end
	local given = options or {}
	return Split({ axis = axis, first = children[1], second = children[2], share = given.share or false, least = given.least or 0.2 })
end

local SplitNavigation = component(function(props)
	return function()
		local showing = props.showing
		if env.values.widthClass == "regular" then
			return row({
				stack({ props.list() }):width(props.width):frame({ maxHeight = math.huge }),
				stack({}):width(1):frame({ maxHeight = math.huge }):background("separator"),
				stack({ props.detail() }):frame(WHOLE):grow():id("detail"),
			}):frame(WHOLE)
		end
		local list = stack({ props.list() }):frame(WHOLE):id("list")
		if not showing.value then
			return stack({ list }):frame(WHOLE)
		end
		list.kind = "Offstage"
		local detail = stack({ props.detail() })
			:frame(WHOLE)
			:background("background")
			:transition(view.use(controls.pageKey))
			:id("detail")
			:provide(controls.backKey, function()
				showing.value = false
			end)
		return stack({ list, detail }):frame(WHOLE)
	end
end)

function more.SplitNavigation(showing: any, list: () -> any, detail: () -> any, options: any): any
	return SplitNavigation({ showing = showing, list = list, detail = detail, width = options and options.width or 320 })
end

local function sorter(sort: any): (any, any) -> boolean
	if type(sort) == "function" then
		return sort
	end
	local isFalling = string.sub(sort, 1, 1) == "-"
	local name = if isFalling then string.sub(sort, 2) else sort
	return function(first, second)
		if isFalling then
			return first[name] > second[name]
		end
		return first[name] < second[name]
	end
end

function more.query(source: any, options: any): any
	return reactive.computed(function()
		local items = if source.items then source.items else source.value
		local found = {}
		for _, item in items do
			if not options.where or options.where(item) then
				table.insert(found, item)
			end
		end
		if options.sort then
			local comes = sorter(options.sort)
			local places = {}
			for index, item in found do
				places[item] = index
			end
			table.sort(found, function(first, second)
				if comes(first, second) then
					return true
				end
				return not comes(second, first) and places[first] < places[second]
			end)
		end
		if options.most and #found > options.most then
			found = table.move(found, 1, options.most, 1, {})
		end
		return table.freeze(found)
	end)
end

function more.parts(group: any): { any }
	local found = {}
	for _, child in group.children or {} do
		if child and child.kind == "Group" then
			for _, inner in more.parts(child) do
				table.insert(found, inner)
			end
		elseif child then
			table.insert(found, child)
		end
	end
	return found
end

local RemotePicture = component(function(props)
	local found: any = reactive.state({ state = "loading" })
	local name: string? = nil
	local function forget()
		if name then
			system.phone.forgetPicture(name)
			name = nil
		end
	end
	return function()
		local now = found.value
		return stack({
			if now.state == "ready"
				then controls.Picture(now.name, props.options)
				elseif now.state == "failed" then props.options.failed or stack({}):background("surface"):frame(WHOLE)
				else props.options.placeholder or controls.Progress(),
		})
			:task(function()
				found.value = { state = "loading" }
				forget()
				name = system.phone.getPicture(props.address)
				found.value = if name then { state = "ready", name = name } else { state = "failed" }
			end, props.address)
			:onDisappear(forget)
	end
end)

function more.RemotePicture(address: string, options: any): any
	return RemotePicture({ address = address, options = options or {} })
end
more.phone = system.phone
more.files = system.files
more.texts = system.texts
more.fetch = system.fetch
more.settings = system.settings

local tableKey, TableStyle = styled("table", function(given)
	return column({ given.header, controls.Divider(), given.rows }):frame(WHOLE)
end)
more.TableStyle = TableStyle

local Table = component(function(props)
	return function()
		local columns, options = props.columns, props.options
		local order = options.order
		local sorted = props.items
		local by = order and order.value
		local function line(draw: (any, number) -> any): any
			local cells = {}
			for index, given in columns do
				local cell = stack({ draw(given, index) }):frame(FILL):align(given.align or "leading")
				cells[index] = if given.width then cell:width(given.width) else cell:grow()
			end
			return row(cells):gap(12):padding({ leading = 16, trailing = 16, top = 8, bottom = 8 })
		end
		if by then
			local read = columns[by.column].value
			sorted = table.clone(sorted)
			table.sort(sorted, function(left, right)
				local one, two = read(left), read(right)
				if one == two then
					return false
				end
				return (one < two) ~= (by.descending == true)
			end)
		end
		local header = line(function(given, index)
			local title = text(given.title):font("footnote"):bold():lineLimit(1)
			if not order then
				return title
			end
			local isSorted = by and by.column == index
			return controls
				.Button(row({ title, if isSorted then controls.Icon(if by.descending then "down" else "up"):font("caption") else false }):gap(4), function()
					order.value = { column = index, descending = isSorted and not by.descending or false }
				end)
				:describe({ value = if not isSorted then "" elseif by.descending then "falling" else "rising" })
		end)
		local list = controls.List(sorted, props.key, function(item)
			return line(function(given)
				local draw: (any) -> any = given.draw or function(shown)
					return text(given.value(shown))
				end
				return draw(item)
			end)
		end)
		if options.selection then
			list:selection(options.selection)
		end
		return view.use(tableKey)({ header = header, rows = list })
	end
end)

function more.Table(columns: { any }, items: { any }, key: (any) -> any, options: any): any
	if #columns == 0 then
		error("a table needs columns", 2)
	end
	return Table({ columns = columns, items = items, key = key, options = options or {} })
end

function more.EditButton(editing: any): any
	return controls.Button(if editing.value then words("Done") else words("Edit"), function()
		editing.value = not editing.value
	end)
end

return more
