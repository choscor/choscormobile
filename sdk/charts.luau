--!strict

local controls = require("@choscormobile/controls") :: any
local dates = require("@choscormobile/dates")
local view = require("@choscormobile/view")
local words = require("@choscormobile/words")

local charts = {}
local component, styled = view.component, view.styled
local text, row, column, stack = controls.Text, controls.Row, controls.Column, controls.Stack
local WHOLE = { maxWidth = math.huge, maxHeight = math.huge }
local EPOCH = dates.date({ year = 2000, month = 1, day = 1 })
local DAY = 86400
local MOST_TICKS = 100
local LABEL_WIDTH = 40
local LABEL_HEIGHT = 20
local FADES = { 1, 0.6, 0.35, 0.2 }

type Scale = {
	low: number,
	high: number,
	names: { string }?,
	places: { [string]: number },
	isDate: boolean,
	ticks: { number },
	format: (number) -> string,
}
type Point = { x: any, y: any, series: string?, low: number?, size: number?, label: string? }
type Spot = { across: number, from: number, to: number, point: Point, size: number }

local KINDS: { [string]: true } = { bars = true, line = true, area = true, points = true, rule = true, sectors = true }
local LINES: { [string]: true } = { straight = true, smooth = true, steps = true }

local function isDate(value: any): boolean
	return type(value) == "table" and value.year ~= nil
end

local function niceStep(range: number, wanted: number): number
	local rough = range / math.max(wanted, 1)
	local size = 10 ^ math.floor(math.log10(rough))
	for _, times in { 1, 2, 2.5, 5 } do
		if size * times >= rough * 0.999 then
			return size * times
		end
	end
	return size * 10
end

local function decimals(step: number): number
	for places = 0, 6 do
		local shifted = step * 10 ^ places
		if math.abs(shifted - math.round(shifted)) < 1e-6 then
			return places
		end
	end
	return 6
end

local function readScale(values: { any }, options: any, fromZero: boolean, padding: number): Scale
	local first = values[1]
	local scale: Scale = { low = 0, high = 1, places = {}, isDate = isDate(first), ticks = {}, format = tostring }
	if type(first) == "string" then
		local names: { string } = {}
		for _, name in options.order or values do
			if not scale.places[name] then
				table.insert(names, name)
				scale.places[name] = #names
			end
		end
		for _, name in values do
			if not scale.places[name] then
				error(`the chart's order leaves out '{name}'`, 0)
			end
		end
		scale.names = names
		scale.low, scale.high = 0.5, #names + 0.5
		for place = 1, #names, math.max(math.ceil(#names / (options.ticks or 8)), 1) do
			table.insert(scale.ticks, place)
		end
		local format: (any) -> string = options.format or tostring
		scale.format = function(place: number)
			return format(names[place])
		end
		return scale
	end
	local low, high = math.huge, -math.huge
	for _, value in values do
		local number: number = if scale.isDate then dates.between(EPOCH, value) else value
		if type(number) ~= "number" or number ~= number or math.abs(number) == math.huge then
			error("a chart needs values that are all numbers, all names or all dates", 0)
		end
		low, high = math.min(low, number), math.max(high, number)
	end
	local function limit(value: any): number?
		return if isDate(value) then dates.between(EPOCH, value) else value
	end
	if low > high then
		low, high = 0, 1
	end
	if fromZero then
		low, high = math.min(low, 0), math.max(high, 0)
	end
	if low == high then
		low, high = low - 0.5, high + 0.5
	end
	local wanted = options.ticks or 4
	local step = if scale.isDate then math.max(math.ceil((high - low) / DAY / wanted), 1) * DAY else niceStep(high - low, wanted)
	if options.step then
		step = options.step
	end
	if padding == 0 and not scale.isDate then
		low, high = math.floor(low / step) * step, math.ceil(high / step) * step
	else
		low, high = low - padding, high + padding
	end
	scale.low, scale.high = limit(options.min) or low, limit(options.max) or high
	if scale.high <= scale.low or (scale.high - scale.low) / step > MOST_TICKS then
		error("a chart's scale needs a min below its max, and at most 100 ticks", 0)
	end
	local start = math.ceil(scale.low / step - 1e-9)
	for place = 0, math.floor(scale.high / step + 1e-9) - start do
		table.insert(scale.ticks, (start + place) * step)
	end
	local places = decimals(step)
	local format: ((any) -> string)? = options.format
	scale.format = function(number)
		local value: any = if scale.isDate then dates.add(EPOCH, { seconds = number }) else number
		if format then
			return format(value)
		end
		return if scale.isDate then dates.formatDate(value, "d MMM") else dates.formatNumber(value, { places = places })
	end
	return scale
end

local function locate(scale: Scale, value: any): number
	if scale.names then
		return scale.places[value] or error(`the chart has no '{value}'`, 0)
	end
	return if scale.isDate then dates.between(EPOCH, value) else value
end

local function show(scale: Scale, value: any): string
	return scale.format(locate(scale, value))
end

local function smallestGap(scale: Scale, points: { Point }): number
	if scale.names then
		return 1
	end
	local all: { number } = {}
	for index, point in points do
		all[index] = locate(scale, point.x)
	end
	table.sort(all)
	local least = math.huge
	for index = 2, #all do
		local gap = all[index] - all[index - 1]
		if gap > 0 then
			least = math.min(least, gap)
		end
	end
	return if least == math.huge then (if scale.isDate then DAY else 1) else least
end

local function slopes(spots: { any }, edge: string): { [any]: number }
	local found: { [any]: number } = {}
	local before = 0
	for place, spot in spots do
		local after = 0
		local other = spots[place + 1]
		if other and other.across ~= spot.across then
			after = (other[edge] - spot[edge]) / (other.across - spot.across)
		end
		if place == 1 then
			found[spot] = after
		elseif not other then
			found[spot] = before
		else
			found[spot] = if before * after > 0 then 2 * before * after / (before + after) else 0
		end
		before = after
	end
	return found
end

local function trace(pen: any, spots: { any }, edge: string, bend: string, isOpen: boolean, backwards: boolean)
	local before: any = nil
	local slope = if bend == "smooth" then slopes(spots, edge) else {}
	for place = 1, #spots do
		local spot = spots[if backwards then #spots - place + 1 else place]
		if not before then
			if isOpen then
				pen:move(spot.across, spot[edge])
			else
				pen:line(spot.across, spot[edge])
			end
		elseif bend == "smooth" then
			local reach = (spot.across - before.across) / 3
			pen:curve(before.across + reach, before[edge] + reach * slope[before], spot.across - reach, spot[edge] - reach * slope[spot], spot.across, spot[edge])
		elseif bend == "steps" then
			local middle = (before.across + spot.across) / 2
			pen:line(middle, before[edge]):line(middle, spot[edge]):line(spot.across, spot[edge])
		else
			pen:line(spot.across, spot[edge])
		end
		before = spot
	end
end

local chartKey, ChartStyle = styled("chart", function(given)
	local legend = {}
	for index, entry in given.legend do
		legend[index] = row({
			stack({}):width(10):height(10):background(entry.color):opacity(entry.opacity),
			text(entry.name):font("caption"),
		}):gap(4)
	end
	return column({
		given.plot,
		if #legend > 0 then row(legend):gap(12):align("center") else false,
	})
		:frame(WHOLE)
		:gap(8)
end)
charts.ChartStyle = ChartStyle

type Paint = { color: any, opacity: number }

local function paints(marks: { any }, colors: any): ({ [string]: Paint }, { any })
	local found: { [string]: Paint } = {}
	local legend = {}
	local count = 0
	local function add(name: string)
		if found[name] then
			return
		end
		count += 1
		local color = colors and (colors[name] or colors[count])
		local paint = { color = color or "text", opacity = if color then 1 else FADES[(count - 1) % #FADES + 1] }
		found[name] = paint
		table.insert(legend, { name = name, color = paint.color, opacity = paint.opacity })
	end
	for _, mark in marks do
		for _, point in mark.points or {} do
			local name = if mark.draw == "sectors" then point.x else point.series or mark.name
			if name then
				add(name)
			end
		end
	end
	return found, legend
end

local function drawBars(mark: any, layers: { any }, at: any, paintOf: (string?) -> Paint, size: any)
	local piles: { [number]: { up: number, down: number } } = {}
	local order: { string } = {}
	local groups: { [string]: { any } } = {}
	local known: { [string]: number } = {}
	for _, point in mark.points do
		local name = point.series or ""
		if not known[name] then
			table.insert(order, name)
			known[name] = #order
			groups[name] = {}
		end
	end
	local wide = at.band * (mark.width or 0.7)
	local each = if mark.grouped then wide / #order else wide
	for _, point in mark.points do
		local name = point.series or ""
		local place = locate(at.x, point.x)
		local pile = piles[place] or { up = 0, down = 0 }
		piles[place] = pile
		local from = point.low or 0
		local to = point.y
		if point.low == nil and not mark.grouped then
			if to >= 0 then
				from = pile.up
				pile.up += to
				to = pile.up
			else
				from = pile.down
				pile.down += to
				to = pile.down
			end
		end
		local left = at.across(place) - wide / 2 + (if mark.grouped then (known[name] - 1) * each else 0)
		table.insert(groups[name], { left = left, from = at.down(from), to = at.down(to) })
	end
	for _, name in order do
		local paint = paintOf(if name ~= "" then name else mark.name)
		local drawn = controls.Path(size, function(pen)
			for _, bar in groups[name] do
				pen:move(bar.left, bar.from):line(bar.left + each, bar.from):line(bar.left + each, bar.to):line(bar.left, bar.to):close()
			end
		end)
		layers[#layers + 1] = drawn:fill(mark.color or paint.color):opacity(paint.opacity):frame(size)
	end
end

local function drawLines(mark: any, layers: { any }, at: any, paintOf: (string?) -> Paint, size: any)
	local order: { string } = {}
	local groups: { [string]: { Spot } } = {}
	local piled: { [number]: number } = {}
	for _, point in mark.points do
		local name = point.series or ""
		if not groups[name] then
			groups[name] = {}
			table.insert(order, name)
		end
		local place = locate(at.x, point.x)
		local from, to = point.low or 0, point.y
		if mark.draw == "area" and mark.stacked then
			from = piled[place] or 0
			to += from
			piled[place] = to
		end
		table.insert(groups[name], {
			across = at.across(place),
			from = at.down(math.clamp(from, at.y.low, at.y.high)),
			to = at.down(to),
			point = point,
			size = point.size or mark.size or 8,
		})
	end
	local bend = mark.bend or "straight"
	for _, name in order do
		local spots = groups[name]
		local paint = paintOf(if name ~= "" then name else mark.name)
		local color = mark.color or paint.color
		local drawn: any
		if mark.draw == "points" then
			drawn = controls.Path(size, function(pen)
				for _, spot in spots do
					if mark.symbol == "square" then
						local half = spot.size / 2
						pen:move(spot.across - half, spot.to - half):line(spot.across + half, spot.to - half):line(spot.across + half, spot.to + half):line(spot.across - half, spot.to + half):close()
					else
						pen:move(spot.across + spot.size / 2, spot.to):arc(spot.across, spot.to, spot.size / 2, 0, 360):close()
					end
				end
			end):fill(color)
		elseif mark.draw == "area" then
			drawn = controls.Path(size, function(pen)
				trace(pen, spots, "to", bend, true, false)
				trace(pen, spots, "from", bend, false, true)
				pen:close()
			end):fill(color)
		else
			drawn = controls.Path(size, function(pen)
				trace(pen, spots, "to", bend, true, false)
			end):stroke(color, { width = mark.width or 2, cap = "round", join = "round", dash = mark.dash })
		end
		layers[#layers + 1] = drawn:opacity(paint.opacity * (if mark.draw == "area" then 0.5 else 1)):frame(size)
	end
end

local function drawRule(mark: any, layers: { any }, at: any, size: any)
	local label: any = if mark.name then text(mark.name):font("caption") else nil
	local isAcross = mark.y ~= nil
	local place = if isAcross then at.down(mark.y) else at.across(locate(at.x, mark.x))
	layers[#layers + 1] = controls
		.Path(size, function(pen)
			if isAcross then
				pen:move(0, place):line(size.width, place)
			else
				pen:move(place, 0):line(place, size.height)
			end
		end)
		:stroke(mark.color or "text", { width = mark.width or 1, dash = mark.dash })
		:frame(size)
	if label then
		layers[#layers + 1] = if isAcross then stack({ label }):frame(size):align("topTrailing"):offset(0, place - LABEL_HEIGHT) else label:position(place, LABEL_HEIGHT / 2)
	end
end

local function drawSectors(mark: any, size: any, paintOf: (string?) -> Paint, chosen: any): any
	local total = 0
	for _, point in mark.points do
		if point.y < 0 then
			error("a sector can't be smaller than nothing", 0)
		end
		total += point.y
	end
	local radius = math.min(size.width, size.height) / 2
	local x, y = size.width / 2, size.height / 2
	local hole = radius * math.clamp(mark.hole or 0, 0, 0.95)
	local gap = if #mark.points > 1 then mark.gap or 1 else 0
	local layers = {}
	local angle = -90
	for index, point in mark.points do
		local turn = if total > 0 then point.y / total * 360 else 0
		local from, to = angle + gap / 2, angle + turn - gap / 2
		angle += turn
		if to <= from then
			continue
		end
		local paint = paintOf(point.x)
		local isFaded = chosen ~= nil and chosen ~= point.x
		layers[#layers + 1] = controls
			.Path(size, function(pen)
				pen:arc(x, y, radius, from, to)
				if hole > 0 then
					pen:arc(x, y, hole, to, from)
				else
					pen:line(x, y)
				end
				pen:close()
			end)
			:fill(paint.color)
			:opacity(paint.opacity * (if isFaded then 0.3 else 1))
			:frame(size)
			:id(index)
	end
	return stack(layers):frame(size)
end

local function sectorAt(mark: any, size: any, at: any): any
	local x, y = at.x - size.width / 2, at.y - size.height / 2
	local radius = math.min(size.width, size.height) / 2
	local far = math.sqrt(x * x + y * y)
	if far > radius or far < radius * (mark.hole or 0) then
		return nil
	end
	local total = 0
	for _, point in mark.points do
		total += point.y
	end
	local wanted = (math.deg(math.atan2(y, x)) + 90) % 360 / 360 * total
	for _, point in mark.points do
		wanted -= point.y
		if wanted <= 0 then
			return point.x
		end
	end
	return nil
end

local function same(left: any, right: any): boolean
	return left == right or (isDate(left) and isDate(right) and dates.between(left, right) == 0)
end

local function gather(marks: { any }): ({ Point }, { any }, { any }, boolean, boolean)
	local points, across, down = {}, {}, {}
	local hasBars, fromZero = false, false
	for _, mark in marks do
		if mark.draw == "rule" then
			if mark.y ~= nil then
				table.insert(down, mark.y)
			else
				table.insert(across, mark.x)
			end
		end
		hasBars = hasBars or mark.draw == "bars"
		fromZero = fromZero or mark.draw == "bars" or mark.draw == "area"
		local up: { [any]: number }, under: { [any]: number } = {}, {}
		for _, point in mark.points or {} do
			table.insert(points, point)
			table.insert(across, point.x)
			if type(point.y) ~= "number" then
				error("a point in a chart needs a number as its y", 0)
			end
			local name = if isDate(point.x) then dates.between(EPOCH, point.x) else point.x
			local isPiled = point.low == nil and ((mark.draw == "bars" and not mark.grouped) or (mark.draw == "area" and mark.stacked))
			if isPiled then
				local pile = if point.y >= 0 then up else under
				pile[name] = (pile[name] or 0) + point.y
				table.insert(down, pile[name])
			else
				table.insert(down, point.y)
				table.insert(down, point.low)
			end
		end
	end
	return points, across, down, hasBars, fromZero
end

local Chart = component(function(props)
	return function()
		local marks, options = props.marks, props.options
		local colorOf, legend = paints(marks, options.colors)
		local function paintOf(name: string?): Paint
			local found = name and colorOf[name]
			return found or { color = "text", opacity = 1 }
		end
		local selection = options.selection
		local picked = selection and selection.value
		local first = marks[1]
		local pie = if first and first.draw == "sectors" then first else nil
		local points, acrossValues, downValues, hasBars, fromZero = gather(marks)
		local function step(up: boolean)
			local seen: { any } = {}
			local here: number? = nil
			for _, point in points do
				local last = seen[#seen]
				if last == nil or not same(last, point.x) then
					table.insert(seen, point.x)
					if picked ~= nil and same(picked, point.x) then
						here = #seen
					end
				end
			end
			if selection and #seen > 0 then
				local after = if here then here + (if up then 1 else -1) elseif up then 1 else #seen
				selection.value = seen[math.clamp(after, 1, #seen)]
			end
		end
		local function say(format: (any) -> string, number: (number) -> string): string
			local parts = {}
			for _, point in points do
				if picked == nil or same(picked, point.x) then
					if #parts == 12 then
						table.insert(parts, "…")
						break
					end
					local name = if point.series then `{point.series} ` else ""
					table.insert(parts, `{format(point.x)}: {name}{number(point.y)}`)
				end
			end
			return table.concat(parts, ", ")
		end
		local function finish(plot: any, value: string): any
			local made = stack({
				view.use(chartKey)({ plot = plot, legend = if options.legend == false then {} else legend }):describe({ hidden = true }),
			})
				:frame(WHOLE)
				:describe({ role = if selection then "slider" else "picture", label = options.title or words("Chart"), value = value })
			return if selection then made:onAdjust(step) else made
		end
		if pie then
			local plot = controls.Measured(function(size: any)
				local drawn = drawSectors(pie, size, paintOf, picked)
				if options.center then
					drawn:overlay(options.center)
				end
				if selection then
					local function choose(at: any)
						selection.value = sectorAt(pie, size, at)
					end
					drawn:onTap(choose):onDrag(function(drag)
						choose(drag.at)
					end, "horizontal")
				end
				return drawn
			end)
			return finish(plot, say(tostring, function(number)
				return dates.formatNumber(number, { places = decimals(number) })
			end))
		end
		local yScale = readScale(downValues, options.y or {}, fromZero, 0)
		local rough = readScale(acrossValues, table.clone(options.x or {}), false, if #acrossValues > 0 and isDate(acrossValues[1]) then 1 else 0)
		local gap = smallestGap(rough, points)
		local xScale = if hasBars and not rough.names then readScale(acrossValues, options.x or {}, false, gap / 2) else rough
		local yOptions, xOptions = options.y or {}, options.x or {}
		local leftRoom = if yOptions.hidden then 0 else LABEL_WIDTH
		local lowRoom = if xOptions.hidden then 0 else LABEL_HEIGHT
		local plot = controls.Measured(function(room: any)
			local width, height = math.max(room.width - leftRoom, 1), math.max(room.height - lowRoom, 1)
			local range = xScale.high - xScale.low
			local full = if options.visible then width * math.max(range / options.visible, 1) else width
			local size = { width = full, height = height }
			local function across(place: number): number
				return (place - xScale.low) / range * full
			end
			local function down(value: number): number
				return height - (value - yScale.low) / (yScale.high - yScale.low) * height
			end
			local at = { x = xScale, y = yScale, across = across, down = down, band = gap / range * full }
			local layers: { any } = {}
			if yOptions.lines ~= false then
				layers[1] = controls
					.Path(size, function(pen)
						for _, tick in yScale.ticks do
							pen:move(0, down(tick)):line(full, down(tick))
						end
					end)
					:stroke("separator", 1)
					:frame(size)
			end
			for _, mark in marks do
				if mark.draw == "bars" then
					drawBars(mark, layers, at, paintOf, size)
				elseif mark.draw == "rule" then
					drawRule(mark, layers, at, size)
				elseif #mark.points > 0 then
					drawLines(mark, layers, at, paintOf, size)
				end
			end
			if picked ~= nil then
				drawRule({ x = picked, dash = { 4, 4 } }, layers, at, size)
			end
			local area = stack(layers):frame(size):align("topLeading")
			if options.visible or xOptions.min or xOptions.max or yOptions.min or yOptions.max then
				area:clip()
			end
			local over: (any, any) -> any = options.over
			if over ~= nil then
				local function place(x: any, y: number): any
					return { x = across(locate(xScale, x)), y = down(y) }
				end
				area:overlay(over(place, size), "topLeading")
			end
			if selection then
				local function choose(place: any)
					local nearest, least = nil, math.huge
					for _, point in points do
						local far = math.abs(across(locate(xScale, point.x)) - place.x)
						if far < least then
							nearest, least = point.x, far
						end
					end
					selection.value = nearest
				end
				area:onDrag(function(drag)
					choose(drag.at)
				end, if options.visible then "held" else "horizontal")
				area:onTap(choose)
			end
			local below: { any } = {}
			if not xOptions.hidden then
				for index, tick in xScale.ticks do
					below[index] = text(xScale.format(tick)):font("caption"):lineLimit(1):fixedSize("horizontal"):position(math.clamp(across(tick), 12, math.max(full - 12, 12)), LABEL_HEIGHT / 2)
				end
			end
			local body = column({ area, stack(below):width(full):height(lowRoom):align("topLeading") })
			local beside: { any } = {}
			if not yOptions.hidden then
				for index, tick in yScale.ticks do
					beside[index] = text(yScale.format(tick)):font("caption"):lineLimit(1):frame({ width = leftRoom - 6, align = "trailing" }):position((leftRoom - 6) / 2, math.clamp(down(tick), 7, math.max(height, 7)))
				end
			end
			return row({
				stack(beside):width(leftRoom):height(room.height):align("topLeading"),
				if full > width then stack({ controls.Scroll("horizontal", { body }):scroller(props.scroller) }):width(width):height(room.height) else body,
			})
		end)
		local named = column({
			yOptions.label and text(yOptions.label):font("caption"):frame({ maxWidth = math.huge, align = "leading" }),
			plot,
			xOptions.label and text(xOptions.label):font("caption"),
		}):frame(WHOLE):gap(4)
		return finish(named, say(function(value)
			return show(xScale, value)
		end, function(value)
			local format: (any) -> string = yOptions.format or function(number)
				return dates.formatNumber(number, { places = decimals(number) })
			end
			return format(value)
		end))
	end
end)

function charts.Chart(marks: { any }, options: any): any
	for _, mark in marks do
		if not KINDS[mark.draw] then
			error("a chart draws 'bars', 'line', 'area', 'points', 'rule' or 'sectors'", 2)
		elseif mark.bend and not LINES[mark.bend] then
			error("a line in a chart is 'straight', 'smooth' or goes in 'steps'", 2)
		elseif mark.draw == "sectors" and #marks > 1 then
			error("a chart with sectors has nothing else in it", 2)
		elseif mark.draw == "rule" and (mark.x == nil) == (mark.y == nil) then
			error("a rule in a chart needs an x or a y", 2)
		elseif mark.draw ~= "rule" and type(mark.points) ~= "table" then
			error("a chart needs a list of points", 2)
		end
	end
	local given = options or {}
	return Chart({ marks = marks, options = given, scroller = given.scroller or controls.scroller() })
end

return charts
