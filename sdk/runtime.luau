--!strict

local reactive = require("@choscormobile/reactive")
local env = require("@choscormobile/env")
local motion = require("@choscormobile/motion")
local saved = require("@choscormobile/saved")
local keys = require("@choscormobile/keys")
local system = require("@choscormobile/system")
local task = require("@choscormobile/task")
local view = require("@choscormobile/view")
local widgets = require("@choscormobile/widgets")

type Environment = { key: any, value: any, parent: Environment? }
type Entry = { id: number, visit: number, style: any, changing: any, moving: any, movedAt: number, pace: string?, heard: boolean?, waiting: thread?, thread: thread?, gone: boolean? }
type Scope = reactive.Reader & {
	setup: any,
	body: () -> any,
	tree: any,
	props: any,
	children: { [string]: Scope },
	entries: { [string]: Entry },
	effects: { reactive.Reader },
	heard: { [string]: { any } },
	gone: boolean?,
	widget: any,
	names: { [string]: number },
	olderNames: { [string]: number },
	newNames: number,
	environment: Environment?,
	used: { [any]: any },
	use: (Scope, any) -> any,
	dirty: boolean,
	visit: number,
}

local pictures: { [string]: boolean } = {}
local FITS: { [string]: number } = { natural = 0, inside = 1, cover = 2, stretch = 3 }
local KINDS = { Column = 1, Row = 2, Stack = 3, Text = 4, Spacer = 5, Scroll = 6, Field = 7, Icon = 8, Offstage = 9, Shape = 10, Grid = 11, Picture = 12, First = 13, Frame = 14 }
local NOT_IN_WIDGETS: { [string]: string } = { Scroll = "a scroll view", Field = "a text field", Picture = "a picture", Frame = "another widget" }
local TAP_PAUSE = 0.3
local MOST_PASSES = 16
local MOST_FLIGHTS = 20000
local NAMES_BEFORE_FORGETTING = 1000
local LARGEST = 10000000

local function places(names: { string }): { [string]: number }
	local found = {}
	for index, name in names do
		found[name] = index - 1
	end
	return found
end

local FONTS = places({ "largeTitle", "title", "heading", "body", "callout", "footnote", "caption" })
local ALIGNS = places({
	"center", "top", "bottom", "leading", "trailing", "topLeading", "topTrailing", "bottomLeading", "bottomTrailing",
})
local KEYBOARDS = places({ "default", "number", "digits", "phone", "email", "address" })
local SUBMITS = places({ "return", "done", "go", "next", "search", "send" })
local CAPITALS = places({ "never", "words", "sentences", "always" })
local COLORS = places({
	"text", "secondary", "tertiary", "accent", "danger", "warning", "success", "surface", "background",
	"separator", "placeholder", "white", "black", "clear",
})

local bytes = buffer.create(4096)
local length = 0
local entries: { [number]: Entry } = {}
local nextId = 1
local root: Scope? = nil
local environment: Environment? = nil
local overlays: { any } = {}
local INHERITED = { "tint", "theme", "font", "bold", "textSizes", "direction" }
local surroundings: { look: any, parent: any }? = nil
local slot: number? = nil
local order: number? = nil
local nextName = 0
local emitted = 0
local visited: { Scope } = {}
local afterwards: { () -> () } = {}
local visit = 0
local frames = 0
local stale = true
local drawn: any = nil

local function reserve(count: number): number
	local start = length
	length += count
	if length > buffer.len(bytes) then
		local larger = buffer.create(math.max(length, buffer.len(bytes) * 2))
		buffer.copy(larger, 0, bytes, 0, start)
		bytes = larger
	end
	return start
end

local function writeByte(value: number)
	local at = reserve(1)
	buffer.writeu8(bytes, at, value)
end

local function writeWhole(value: number)
	local at = reserve(4)
	buffer.writeu32(bytes, at, value)
end

local function writeLength(value: number)
	local at = reserve(4)
	buffer.writef32(bytes, at, value)
end

local function writeText(text: string)
	writeWhole(#text)
	local at = reserve(#text)
	buffer.writestring(bytes, at, text)
end

local function readHex(hex: string): number
	local digits = string.match(hex, "^#(%x+)$")
	if not digits or (#digits ~= 6 and #digits ~= 8) then
		error(`'{hex}' is not a color like #RRGGBB or #RRGGBBAA`, 0)
	end
	local opacity = if #digits == 8 then string.sub(digits, 7) else "ff"
	return tonumber(opacity .. string.sub(digits, 1, 6), 16) :: number
end

local function colorNumber(name: string): number
	return COLORS[name] or error(`there is no color '{name}'`, 0)
end

local function fadeHex(hex: string, opacity: number): number
	local value = readHex(hex)
	return math.round(value // 0x1000000 * opacity) * 0x1000000 + value % 0x1000000
end

local function writeColor(color: any)
	if type(color) == "string" then
		writeByte(0)
		writeByte(colorNumber(color))
	elseif color.hex then
		writeByte(1)
		writeWhole(readHex(color.hex))
	elseif color.light then
		writeByte(2)
		writeWhole(readHex(color.light))
		writeWhole(readHex(color.dark))
	elseif type(color.color) == "table" then
		writeByte(1)
		writeWhole(fadeHex(color.color.hex, color.opacity))
	else
		writeByte(3)
		writeByte(math.round(color.opacity * 255))
		writeByte(colorNumber(color.color))
	end
end

local function choice(property: number, choices: { [string]: number }, name: string)
	return function(value: string)
		writeByte(property)
		writeByte(choices[value] or error(`there is no {name} '{value}'`, 0))
		return 1
	end
end

local function measure(property: number)
	return function(value: number)
		writeByte(property)
		writeLength(value)
		return 1
	end
end

local function paint(property: number)
	return function(value: any)
		writeByte(property)
		writeColor(value)
		return 1
	end
end

local function size(value: number): number
	return math.min(value, LARGEST)
end

local function writeCurve(curve: any)
	local points = curve.points
	if points then
		writeByte(0)
		for _, point in points do
			writeLength(point)
		end
		writeWhole(curve.milliseconds)
	else
		writeByte(1)
		writeLength(curve.stiffness)
		writeLength(curve.damping)
	end
	writeWhole(curve.delay)
	writeWhole(curve.repeats)
	writeByte(if curve.reverses then 1 else 0)
end

local function writePoint(point: any)
	writeLength(point.x)
	writeLength(point.y)
end

local function writeInsets(value: any)
	writeLength(value.top or 0)
	writeLength(value.trailing or 0)
	writeLength(value.bottom or 0)
	writeLength(value.leading or 0)
end

local function writePose(pose: any)
	for _, value in { pose.acrossShare, pose.downShare, pose.x, pose.y, pose.scale, pose.opacity, pose.blur } do
		writeLength(value)
	end
end

local function poses(property: number): (any) -> number
	return function(value)
		writeByte(property)
		writePose(value[1])
		writePose(value[2])
		return 1
	end
end

local flights: { [any]: number } = {}
local flown = 0

local function writeGradient(gradient: any)
	writeByte(gradient.spread)
	for _, place in gradient.places do
		writeLength(place)
	end
	writeByte(#gradient.stops)
	for _, stop in gradient.stops do
		writeLength(stop.at)
		writeColor(stop.color)
	end
end

local CAPS: { [string]: number } = { round = 0, butt = 1, square = 2 }
local JOINS: { [string]: number } = { round = 0, miter = 1, bevel = 2 }

local function writeShape(made: any)
	writeByte(made.outline)
	if made.steps then
		writeLength(made.room.width)
		writeLength(made.room.height)
		writeWhole(#made.steps)
		for _, step in made.steps do
			writeByte(step[1])
			for index = 2, #step do
				writeLength(step[index])
			end
		end
	end
	writeLength(made.line)
	if made.line > 0 then
		local stroke = made.stroke
		writeByte(CAPS[stroke.cap or "round"] or error(`there is no line end '{stroke.cap}'`, 0))
		writeByte(JOINS[stroke.join or "round"] or error(`there is no line corner '{stroke.join}'`, 0))
		local dashes = stroke.dash or {}
		writeByte(math.min(#dashes, 16))
		for index = 1, math.min(#dashes, 16) do
			writeLength(dashes[index])
		end
		writeLength(stroke.phase or 0)
	end
	writeLength(made.from)
	writeLength(made.to)
end

local function switch(property: number): (any) -> number
	return function(value)
		writeByte(property)
		writeByte(if value then 1 else 0)
		return 1
	end
end

local ROLES = { plain = 0, button = 1, toggle = 2, slider = 3, heading = 4, picture = 5, field = 6, link = 7, tab = 8 }
local BLENDINGS = {}
for number, name in { "normal", "multiply", "screen", "overlay", "darken", "lighten", "colorDodge", "colorBurn", "softLight", "hardLight", "difference", "exclusion", "hue", "saturation", "color", "luminosity", "atop", "behind", "erase", "darker", "lighter" } do
	BLENDINGS[name] = number - 1
end
local seeking: { id: any, at: number }? = nil

local writers: { [string]: (any) -> number? } = {
	padding = function(value)
		writeByte(1)
		writeInsets(value)
		return 1
	end,
	gap = measure(2),
	width = measure(3),
	height = measure(4),
	grow = measure(5),
	background = paint(6),
	corner = measure(7),
	followsCorner = measure(69),
	font = function(value)
		writeByte(8)
		if type(value) == "number" then
			writeByte(1)
			writeLength(value)
		else
			writeByte(0)
			writeByte(FONTS[value] or error(`there is no font '{value}'`, 0))
		end
		return 1
	end,
	color = paint(9),
	align = choice(10, ALIGNS, "alignment"),
	disabled = function(value)
		writeByte(12)
		writeByte(if value then 1 else 0)
		return 1
	end,
	opacity = measure(13),
	bold = function(value)
		writeByte(15)
		writeByte(if value then 1 else 0)
		return 1
	end,
	lineLimit = function(value)
		writeByte(16)
		writeWhole(value)
		return 1
	end,
	textAlign = choice(17, ALIGNS, "alignment"),
	border = function(value)
		writeByte(18)
		writeColor(value.color)
		writeLength(value.width)
		return 1
	end,
	transition = function(value)
		writeByte(24)
		writePose(value.enter)
		writePose(value.leave)
		writeCurve(value.curve)
		return 1
	end,
	span = function(value)
		writeByte(65)
		writeWhole(value)
		return 1
	end,
	hit = function(value)
		writeByte(66)
		writeLength(value.reach)
		writeByte(if value.round then 1 else 0)
		return 1
	end,
	corners = function(value)
		writeByte(64)
		writeLength(value.topLeading or 0)
		writeLength(value.topTrailing or 0)
		writeLength(value.bottomTrailing or 0)
		writeLength(value.bottomLeading or 0)
		return 1
	end,
	italic = switch(63),
	spills = function(value)
		writeByte(61)
		writeByte(value)
		return 1
	end,
	margins = function(value)
		writeByte(62)
		writeInsets(value)
		return 1
	end,
	swap = poses(59),
	near = poses(60),
	shared = function(value)
		if not flights[value] then
			flown += 1
			if flown % MOST_FLIGHTS == 0 then
				table.clear(flights)
			end
			flights[value] = flown
		end
		writeByte(58)
		writeWhole(flights[value])
		return 1
	end,
	textSizes = function(value)
		writeByte(68)
		writeLength(value.min)
		writeLength(value.max)
		return 1
	end,
	spot = function(value)
		writeByte(67)
		writePoint(value)
		return 1
	end,
	offset = function(value)
		writeByte(26)
		writePoint(value)
		return 1
	end,
	gradient = function(value)
		writeByte(30)
		writeGradient(value)
		return 1
	end,
	shadow = function(value)
		writeByte(31)
		writeColor(value.color)
		writeLength(value.radius)
		writePoint(value)
		return 1
	end,
	clip = function(value)
		writeByte(32)
		writeByte(if value then 1 else 0)
		return 1
	end,
	effects = function(value)
		writeByte(55)
		writeLength(value.blur or 0)
		writeLength(value.brightness or 0)
		writeLength(value.contrast or 1)
		writeLength(value.saturation or 1)
		writeLength(value.hueRotate or 0)
		writeByte(if value.invert then 1 else 0)
		if value.multiply then
			writeByte(1)
			writeColor(value.multiply)
		else
			writeByte(0)
		end
		writeByte(BLENDINGS[value.blend or "normal"] or error(`there is no blending '{value.blend}'`, 0))
		writeByte(if value.tilt then 1 else 0)
		for _, number in value.tilt or {} do
			writeLength(number)
		end
		writeByte(if value.transform then 1 else 0)
		for _, number in value.transform or {} do
			writeLength(number)
		end
		return 1
	end,
	material = choice(56, { thin = 0, regular = 1, thick = 2 }, "material"),
	rotation = measure(33),
	direction = choice(70, { leftToRight = 0, rightToLeft = 1 }, "direction"),
	flipsWithDirection = switch(71),
	theme = choice(34, { light = 0, dark = 1 }, "theme"),
	tint = paint(35),
	hidden = function(value)
		writeByte(36)
		writeByte(if value then 1 else 0)
		return 1
	end,
	aspectRatio = function(value)
		writeByte(37)
		writeLength(value.ratio)
		writeByte(if value.covers then 1 else 0)
		return 1
	end,
	fixedSize = function(value)
		writeByte(38)
		writeByte(if value.across then 1 else 0)
		writeByte(if value.down then 1 else 0)
		return 1
	end,
	layoutPriority = measure(39),
	zIndex = measure(40),
	describe = function(value)
		writeByte(43)
		writeText(value.label or "")
		writeText(tostring(value.value or ""))
		writeText(value.hint or "")
		writeText(value.language or "")
		writeText(value.group or "")
		writeByte(ROLES[value.role or "plain"] or error(`there is no role '{value.role}'`, 0))
		writeByte(if value.chosen then 1 else 0)
		writeByte(if value.hidden then 1 else 0)
		return 1
	end,
	snaps = choice(52, { free = 0, pages = 1, views = 2 }, "snapping"),
	pinned = switch(53),
	underline = switch(44),
	strikethrough = switch(45),
	lineSpacing = measure(46),
	letterSpacing = measure(47),
	truncate = choice(48, { ["end"] = 0, start = 1, middle = 2 }, "truncation"),
	shrinkText = measure(49),
	textCase = choice(50, { normal = 0, upper = 1, lower = 2 }, "text case"),
	evenDigits = switch(51),
	redacted = switch(54),
	selectable = switch(57),
	focused = function(value)
		writeByte(42)
		writeByte(if value then 1 else 0)
		return 1
	end,
	scroller = function(jump)
		writeByte(41)
		writeWhole(jump.number)
		writeByte(if jump.glides then 1 else 0)
		if jump.id == nil then
			writeByte(0)
			writeLength(jump.offset)
		else
			writeByte(1)
			seeking = { id = jump.id, at = length }
			writeWhole(0)
			writeLength(jump.share)
		end
		return 1
	end,
	scale = measure(27),
	layer = function(value)
		writeByte(29)
		writeByte(value)
		return 1
	end,
	frame = function(value)
		local count = 0
		for index, name in { "minWidth", "maxWidth", "minHeight", "maxHeight" } do
			if value[name] then
				writeByte(18 + index)
				writeLength(size(value[name]))
				count += 1
			end
		end
		return count
	end,
}

local HANDLERS = { "onTap", "onPress", "onDrag", "onLongPress", "onPinch", "onText", "onSubmit", "onFocus", "onRows", "onAppear", "onDisappear", "onChange", "onRefresh", "onResize", "onVisible", "onScroll", "onScrollPhase", "onAdjust", "onHeard", "task", "animate", "darkBars" }

local function call(action: ((...any) -> ())?, ...: any)
	if action ~= nil then
		task.run(action, ...)
	end
end

local function handles(made: any): boolean
	if made.look.touchable == false or made.look.focusable ~= nil or made.kind == "Scroll" or made.kind == "Field" then
		return true
	end
	for _, name in HANDLERS do
		if made.look[name] then
			return true
		end
	end
	return false
end

local function hasLook(made: any): boolean
	if made.layers then
		return true
	end
	for name in made.look do
		if writers[name] or name == "onTap" or name == "onPress" or name == "onDrag" or name == "onLongPress" or name == "onPinch" or name == "onResize" or name == "onVisible" or name == "onAdjust" or name == "onHeard" or name == "animate" or name == "darkBars" or name == "touchable" or name == "focusable" then
			return true
		end
	end
	return false
end

local function startTask(entry: Entry)
	local job = entry.style.task
	if job then
		table.insert(afterwards, function()
			if entry.style.task and not entry.gone then
				entry.thread = coroutine.running()
				job.action()
			end
		end)
	end
end

local darkViews = 0
local toldDark = false

local function stopTask(entry: Entry)
	local thread = entry.thread
	entry.thread = nil
	if thread then
		task.cancel(thread)
	end
end

local function countDark(before: any, after: any)
	darkViews += (if after then 1 else 0) - (if before then 1 else 0)
end

local function track(made: any, scope: Scope, path: string): Entry
	local entry = scope.entries[path]
	local style = made.look
	if not entry then
		local fresh: Entry = { id = nextId, visit = visit, style = style, changing = style.onChange, moving = style.animate, movedAt = 0 }
		entry = fresh
		nextId += 1
		scope.entries[path] = fresh
		countDark(nil, style.darkBars)
		if style.onAppear then
			table.insert(afterwards, style.onAppear)
		end
		startTask(fresh)
	elseif entry.visit == visit then
		error(`two views have the id '{made.name}'`, 0)
	end
	countDark(entry.style.darkBars, style.darkBars)
	for index, change in style.onChange or {} do
		local before = entry.changing and entry.changing[index]
		if before and change.value ~= before.value then
			table.insert(afterwards, function()
				change.action(change.value)
			end)
		end
	end
	entry.changing = style.onChange
	local running, job = entry.style.task, style.task
	if entry.visit ~= visit and (running and running.id) ~= (job and job.id) then
		stopTask(entry)
		entry.style = style
		startTask(entry)
	end
	local animate, moving = style.animate, entry.moving
	if animate and moving and animate.value ~= moving.value then
		entry.movedAt = frames
	end
	entry.moving = animate
	if style.wantsReader ~= nil then
		if style.wantsReader and not entry.heard then
			local id = entry.id
			table.insert(afterwards, function()
				system.ask("listen", tostring(id))
			end)
		end
		entry.heard = style.wantsReader
	end
	entry.style = style
	entry.visit = visit
	entries[entry.id] = entry
	return entry
end

local function leave(entry: Entry)
	entries[entry.id] = nil :: any
	entry.gone = true
	countDark(entry.style.darkBars, nil)
	stopTask(entry)
	if entry.style.onDisappear then
		table.insert(afterwards, entry.style.onDisappear)
	end
end

local DRAG_USES: { [string]: number } = { any = 4, horizontal = 64, vertical = 128, held = 262144 }

local function scrollUses(options: any): number
	return (if options.start == "bottom" then 16384 else 0)
		+ (if options.enabled == false then 32768 else 0)
		+ (if options.keyboard == "closes" then 65536 else 0)
		+ (if options.bars == false then 131072 else 0)
end

local function writeEntry(entry: Entry): number
	writeByte(11)
	writeWhole(entry.id)
	local style = entry.style
	local count = 1
	if style.animate and entry.movedAt == frames and not motion.quiet then
		writeByte(25)
		writeCurve(style.animate.curve)
		count += 1
	end
	local uses = (if style.onTap then 1 else 0)
		+ (if style.onPress then 2 else 0)
		+ (if style.blocks then 8 else 0)
		+ (if style.onRows then 16 else 0)
		+ (if style.onLongPress then 32 else 0)
		+ (if style.onDrag then DRAG_USES[style.onDrag.along] else 0)
		+ (if style.onPinch then 256 else 0)
		+ (if style.onRefresh then 512 else 0)
		+ (if style.onResize then 1024 else 0)
		+ (if style.onVisible then 2097152 else 0)
		+ (if style.onHeard then 4194304 else 0)
		+ (if style.focusable then 8388608 elseif style.focusable == false then 16777216 else 0)
		+ (if style.onScroll or style.onScrollPhase then 2048 else 0)
		+ (if style.onAdjust then 8192 else 0)
		+ (if style.scroll then scrollUses(style.scroll) else 0)
		+ (if style.touchable == false then 4096 else 0)
		+ (if style.touches == "first" then 524288 elseif style.touches == "along" then 1048576 else 0)
	if uses == 0 then
		return count
	end
	writeByte(14)
	writeWhole(uses)
	return count + 1
end

local function invalidate(scope: any)
	scope.dirty = true
	if scope.widget and not scope.widget.name then
		return
	elseif scope.widget then
		widgets.invalidate(scope.widget)
	else
		stale = true
	end
end

local function lookup(key: any, from: Environment?): any
	local place = from
	while place do
		if place.key == key then
			return place.value
		end
		place = place.parent
	end
	return key.default
end

local function use(scope: Scope, key: any): any
	local value = lookup(key, scope.environment)
	scope.used[key] = value
	return value
end

local function newScope(setup: any, props: any): Scope
	local scope: any = {
		sources = {},
		invalidate = invalidate,
		setup = setup,
		props = props,
		children = {},
		entries = {},
		effects = {},
		heard = {},
		names = {},
		olderNames = {},
		newNames = 0,
		widget = drawn,
		environment = nil,
		used = {},
		use = use,
		dirty = true,
		tree = false,
		visit = 0,
	}
	return scope
end

function view.effect(action: () -> ())
	local scope: Scope = view.starting
	if not scope or reactive.reader() then
		error("effect belongs at the start of a component, before its body", 2)
	end
	local waiting = true
	local reader: any = { sources = {}, acts = true }
	local function run()
		waiting = false
		if not scope.gone then
			reactive.watch(reader, action :: () -> any)
		end
	end
	function reader.invalidate()
		if not waiting then
			waiting = true
			stale = true
			table.insert(afterwards, run)
		end
	end
	table.insert(scope.effects, reader)
	table.insert(afterwards, run)
end

local function begin(scope: Scope, setup: any, props: any): () -> any
	local outer = view.starting
	view.starting = scope
	local body = setup(props)
	view.starting = outer
	if type(body) ~= "function" then
		error("a component must return a function that returns a view", 0)
	end
	return body
end

local function dispose(scope: Scope)
	scope.gone = true
	for _, reader in scope.effects do
		reactive.forget(reader)
	end
	reactive.forget(scope)
	for _, entry in scope.entries do
		leave(entry)
	end
	for _, child in scope.children do
		dispose(child)
	end
end

local function sweep(scope: Scope)
	for path, entry in scope.entries do
		if entry.visit ~= visit then
			leave(entry)
			scope.entries[path] = nil
		end
	end
	for path, child in scope.children do
		if child.visit ~= visit then
			dispose(child)
			scope.children[path] = nil
		end
	end
end

local propRules = {
	__index = function(self: any, name: any)
		reactive.track(self)
		return self.stored[name]
	end,
	__newindex = function()
		error("a component can't change its own properties", 2)
	end,
	__iter = function(self: any)
		reactive.track(self)
		return next, self.stored
	end,
	__len = function(self: any)
		reactive.track(self)
		return #self.stored
	end,
}

local function newProps(props: any): any
	return setmetatable({ readers = {}, stored = props }, propRules)
end

local function same(old: any, new: any): boolean
	for name, value in old do
		if new[name] ~= value then
			return false
		end
	end
	for name in new do
		if old[name] == nil then
			return false
		end
	end
	return true
end

local function updateProps(props: any, new: any)
	if not same(props.stored, new) then
		props.stored = new
		reactive.announce(props)
	end
end

local writeViews: (made: any, scope: Scope, path: string) -> number

local function checkEnvironment(scope: Scope)
	scope.environment = environment
	if scope.dirty then
		return
	end
	for key, value in scope.used do
		if lookup(key, environment) ~= value then
			scope.dirty = true
			return
		end
	end
end

local function writeScope(scope: Scope): number
	scope.visit = visit
	table.insert(visited, scope)
	if scope.newNames >= NAMES_BEFORE_FORGETTING then
		scope.olderNames, scope.names, scope.newNames = scope.names, {}, 0
	end
	if scope.dirty then
		table.clear(scope.used)
		scope.tree = reactive.watch(scope, scope.body)
		scope.dirty = false
	end
	if type(scope.tree) ~= "table" or not scope.tree.kind then
		error("a body must return a view", 0)
	end
	return writeViews(scope.tree, scope, "")
end

local function writeComponent(made: any, scope: Scope, path: string): number
	local child = scope.children[path]
	if child and child.visit == visit then
		error(`two views have the id '{made.name}'`, 0)
	end
	if child and child.setup ~= made.setup then
		dispose(child)
		child = nil :: any
	end
	if child then
		updateProps(child.props, made.props)
		checkEnvironment(child)
	else
		child = newScope(made.setup, newProps(made.props))
		child.environment = environment
		scope.children[path] = child
		child.body = begin(child, made.setup, child.props)
	end
	return writeScope(child)
end

local function nameFor(scope: Scope, place: string): number
	local name = scope.names[place]
	if not name then
		name = scope.olderNames[place]
		if not name then
			nextName += 1
			name = nextName
		end
		scope.names[place] = name
		scope.newNames += 1
	end
	return name
end

local function writeChildren(made: any, scope: Scope, path: string): number
	local count = 0
	for index, child in made.children do
		if child then
			if type(child) ~= "table" or not child.kind then
				error(`{made.kind} can only hold views, not a {type(child)}`, 0)
			end
			local place = if child.name then `{path}/{type(child.name)}:{child.name}` else `{path}/{index}`
			if child.name or made.kind == "Group" then
				slot = nameFor(scope, place)
				local sought = seeking
				if sought and sought.id == child.name then
					buffer.writeu32(bytes, sought.at, slot :: number)
					seeking = nil
				end
			elseif index ~= emitted + 1 then
				order = index
			end
			count += writeViews(child, scope, place)
			slot, order = nil, nil
		end
	end
	return count
end

local function writeStyle(made: any, entry: Entry?)
	local properties = reserve(1)
	local count = 0
	for name, value in made.look do
		local write = writers[name]
		if write then
			count += write(value) or 0
		end
	end
	if entry then
		count += writeEntry(entry)
	end
	if slot then
		writeByte(23)
		writeWhole(slot)
		count += 1
	elseif order then
		writeByte(28)
		writeWhole(order)
		count += 1
	end
	slot, order = nil, nil
	buffer.writeu8(bytes, properties, count)
end

local function takeProps(made: any)
	local takes = made.takes
	made.takes = false
	local props = table.clone(made.props)
	for name in takes do
		props[name] = made.look[name]
		made.look[name] = nil
	end
	made.props = props
end

local reported: { [any]: { any } } = {}

local function gather(reporting: { [any]: any }): { [any]: { any } }
	local before = {}
	for key in reporting do
		before[key] = reported[key]
		reported[key] = {}
	end
	return before
end

local function isSame(one: { any }?, other: { any }): boolean
	if not one or #one ~= #other then
		return false
	end
	for index, value in other do
		if one[index] ~= value then
			return false
		end
	end
	return true
end

local function deliver(reporting: { [any]: any }, before: { [any]: { any } }, scope: Scope, path: string)
	for key, action in reporting :: { [any]: ({ any }) -> () } do
		local values = reported[key]
		reported[key] = before[key]
		if before[key] then
			table.move(values, 1, #values, #before[key] + 1, before[key])
		end
		local name = `{path}/{key.name}`
		if not isSame(scope.heard[name], values) then
			scope.heard[name] = values
			table.insert(afterwards, function()
				(action :: any)(table.freeze(table.clone(values)))
			end)
		end
	end
end

local function writePlain(made: any, scope: Scope, path: string): number
	local kind = made.kind
	if made.takes then
		takeProps(made)
	end
	if drawn and drawn.name and NOT_IN_WIDGETS[kind] then
		error(`a widget can't hold {NOT_IN_WIDGETS[kind]}`, 0)
	end
	local entry = if not drawn and handles(made) then track(made, scope, path) else nil
	if kind == "Group" then
		if hasLook(made) then
			error("a Group only holds views; use a Column, Row or Stack to change how they look", 0)
		end
		return writeChildren(made, scope, path)
	elseif kind == "Component" and not hasLook(made) then
		return writeComponent(made, scope, path)
	end
	writeByte(KINDS[if kind == "Component" then "Stack" else kind])
	if kind == "Text" or kind == "Icon" or kind == "Frame" then
		writeText(made.text)
	elseif kind == "Picture" then
		if not pictures[made.text] then
			error(`there is no picture '{made.text}'`, 0)
		end
		writeText(made.text)
		writeByte(FITS[made.fit] or error(`a picture can't be '{made.fit}'`, 0))
		writeLength(made.density)
	elseif kind == "Shape" then
		writeShape(made)
	elseif kind == "Grid" then
		if type(made.columns) == "number" then
			writeByte(0)
			writeWhole(made.columns)
		else
			writeByte(1)
			writeLength(made.columns.min)
		end
	elseif kind == "First" then
		writeByte(if made.axis == "horizontal" then 1 elseif made.axis == "vertical" then 2 else 0)
	elseif kind == "Scroll" then
		writeByte(if made.axis == "horizontal" then 1 else 0)
	elseif kind == "Field" then
		if type(made.text) ~= "string" then
			error("a text field needs a state that holds text", 0)
		end
		writeText(made.text)
		writeText(made.placeholder)
		writeByte(if made.secure then 1 else 0)
		writeByte(if made.multiline then 1 else 0)
		writeByte(KEYBOARDS[made.board] or error(`there is no keyboard '{made.board}'`, 0))
		writeByte(SUBMITS[made.submitLabel] or error(`there is no submit label '{made.submitLabel}'`, 0))
		writeByte(CAPITALS[made.capitals] or error(`there are no capitals '{made.capitals}'`, 0))
		writeByte(if made.plain then 1 else 0)
	end
	writeStyle(made, entry)
	local children = reserve(4)
	local outer = emitted
	emitted = 0
	local gathered = if made.reporting then gather(made.reporting) else nil
	local written = if kind == "Component"
		then writeComponent(made, scope, path)
		else writeChildren(made, scope, path)
	if made.layers then
		for index, layer in made.layers do
			written += writeViews(layer, scope, `{path}/layer:{index}`)
		end
	end
	if gathered then
		deliver(made.reporting, gathered, scope, path)
	end
	if made.reports then
		for key, value in made.reports do
			local list = reported[key]
			if list then
				table.insert(list, value)
			end
		end
	end
	emitted = outer + 1
	buffer.writeu32(bytes, children, written)
	return 1
end

local function surround(made: any)
	for _, name in INHERITED do
		if made.look[name] ~= nil then
			surroundings = { look = made.look, parent = surroundings }
			return
		end
	end
end

local function inherited(own: any, before: any, parent: any): any
	local look: any = {}
	for _, name in INHERITED do
		if own[name] ~= before[name] then
			look[name] = own[name]
		end
		local place = parent
		while look[name] == nil and place do
			look[name] = place.look[name]
			place = place.parent
		end
	end
	return look
end

local function around(overlay: any): any
	if next(overlay.look) == nil then
		return overlay.view
	end
	local made = view.new("Stack", { overlay.view })
	made.look = overlay.look
	return made
end

function writeViews(made: any, scope: Scope, path: string): number
	local outer, outside = environment, surroundings
	surround(made)
	if made.provided then
		for key, value in made.provided do
			environment = { key = key, value = value, parent = environment }
		end
	end
	local count = writePlain(made, scope, path)
	if made.presents then
		for index, overlay in made.presents do
			table.insert(overlays, {
				view = overlay.view,
				look = inherited(made.look, overlay.before, outside),
				scope = scope,
				path = `{path}/overlay:{index}`,
				environment = environment,
			})
		end
	end
	environment, surroundings = outer, outside
	return count
end

local function writeAll(scope: Scope, curve: any)
	visit += 1
	length = 0
	seeking = nil
	emitted = 0
	slot, order = nil, nil
	environment, surroundings = nil, nil
	table.clear(overlays)
	table.clear(visited)
	writeByte(KINDS.Stack)
	if curve then
		writeByte(1)
		writeByte(25)
		writeCurve(curve)
	else
		writeByte(0)
	end
	local children = reserve(4)
	local written = writeScope(scope)
	for _, overlay in overlays do
		environment = overlay.environment
		written += writeViews(around(overlay), overlay.scope, overlay.path)
	end
	buffer.writeu32(bytes, children, written)
	for _, seen in visited do
		sweep(seen)
	end
end

local runtime = {}

local NEVER = 0xFFFFFFFF

local function describeWidget(widget: any): { any }
	if widget.scope then
		dispose(widget.scope)
	end
	local scope = newScope(nil, nil)
	scope.widget = widget
	widget.scope = scope
	return reactive.watch(scope, function()
		local faces = {}
		for _, size in widget.sizes do
			table.insert(faces, widget.views(size) or false)
		end
		return faces
	end)
end

local function writeWidget(widget: any, made: any): string
	local outerBytes, outerLength = bytes, length
	bytes = buffer.create(1024)
	local work = afterwards
	afterwards = {}
	drawn = widget
	visit += 1
	length = 0
	seeking, slot, order = nil, nil, nil
	emitted = 0
	environment, surroundings = nil, nil
	writeViews(made, widget.scope, tostring(visit))
	table.clear(overlays)
	table.clear(visited)
	drawn = nil
	afterwards = work
	local written = buffer.readstring(bytes, 0, length)
	bytes, length = outerBytes, outerLength
	return written
end

function view.render(made: any, size: any): string?
	if type(made) ~= "table" or not rawget(made, "kind") or type(size) ~= "table" then
		error("render needs a view and a size with a width and a height", 2)
	end
	local picture: any = {}
	drawn = picture
	picture.scope = newScope(nil, nil)
	drawn = nil
	local written = writeWidget(picture, made)
	dispose(picture.scope)
	return system.render(size, written)
end

local function answer(drawing: string): string
	widgets.send(describeWidget, writeWidget)
	local changes = saved.take()
	local asked = system.take()
	local head = buffer.create(8)
	local soonest = math.min(task.nextWake() or NEVER, NEVER)
	buffer.writeu32(head, 0, if stale then math.min(soonest, 1) else soonest)
	buffer.writeu32(head, 4, #changes)
	return buffer.tostring(head) .. changes .. string.pack("<s4", asked) .. drawing
end

local function frame(): string
	local scope = root
	if not stale or not scope then
		motion.take()
		return answer("")
	end
	frames += 1
	local curve: any = if motion.quiet then nil else motion.take()
	for _ = 1, MOST_PASSES do
		stale = false
		writeAll(scope, curve)
		local work = afterwards
		afterwards = {}
		for _, run in work do
			task.run(run)
		end
		if not stale or motion.pending then
			motion.quiet = false
			if not stale then
				motion.take()
			end
			if toldDark ~= (darkViews > 0) then
				toldDark = darkViews > 0
				system.ask("dark bars", if toldDark then "1" else "0")
			end
			return answer(buffer.readstring(bytes, 0, length))
		end
	end
	error("the screen keeps changing itself; look for an onAppear or onChange that never settles", 0)
end

function runtime.start(names: string): string
	for name in string.gmatch(names, "[^\n]+") do
		pictures[name] = true
	end
	local load: any = require
	local setup: () -> any = load("app")
	if type(setup :: any) ~= "function" then
		error("an app must return a function", 0)
	end
	local scope = newScope(setup, nil)
	scope.body = begin(scope, setup, nil)
	root = scope
	return frame()
end

local PACES = { "idle", "dragging", "coasting", "moving" }
local PHASES = { "began", "moved", "ended", "cancelled" }

local drags: { [number]: any } = {}

local function readDrag(id: number, event: buffer): (any, boolean)
	local phase = PHASES[buffer.readu8(event, 5) + 1]
	local at = { x = buffer.readf32(event, 6), y = buffer.readf32(event, 10) }
	if phase == "began" then
		drags[id] = at
	end
	local start = drags[id] or at
	local ended = phase == "ended" or phase == "cancelled"
	if ended then
		drags[id] = nil
	end
	return {
		start = start,
		at = at,
		cancelled = phase == "cancelled",
		moved = { x = at.x - start.x, y = at.y - start.y },
		size = { width = buffer.readf32(event, 14), height = buffer.readf32(event, 18) },
		speed = { x = buffer.readf32(event, 22), y = buffer.readf32(event, 26) },
	}, ended
end

local function readPinch(event: buffer): (any, boolean)
	local places = {}
	for index = 0, 7 do
		places[index + 1] = buffer.readf32(event, 6 + index * 4)
	end
	local x1, y1, x2, y2 = places[3] - places[1], places[4] - places[2], places[7] - places[5], places[8] - places[6]
	local before, now = math.max(math.sqrt(x1 * x1 + y1 * y1), 1), math.sqrt(x2 * x2 + y2 * y2)
	return {
		scale = now / before,
		rotation = math.deg(math.atan2(x1 * y2 - y1 * x2, x1 * x2 + y1 * y2)),
		center = { x = (places[5] + places[7]) / 2, y = (places[6] + places[8]) / 2 },
	}, buffer.readu8(event, 5) >= 2
end

function runtime.restore(text: string): string
	saved.restore(text)
	return answer("")
end

function runtime.seed(bytes: string): string
	math.randomseed(buffer.readi32(buffer.fromstring(bytes), 0))
	return answer("")
end

function runtime.pick(name: string): string
	system.startPicking(name)
	return answer("")
end

function runtime.answer(answered: string): string
	system.answer(answered)
	return frame()
end

function runtime.press(name: string): string
	keys.pressed(name)
	return frame()
end

function runtime.know(name: string): string
	pictures[name] = true
	return answer("")
end

function runtime.link(text: string): string
	widgets.link(text)
	return frame()
end

function runtime.control(name: string): string
	widgets.control(name)
	return frame()
end

function runtime.surround(text: string): string
	env.update(text)
	return frame()
end

function runtime.tell(message: string): string
	local load: any = require
	local name, text = string.match(message, "^(%w+)\n(.*)$")
	load("@choscormobile/home").update(name, text)
	return frame()
end

function runtime.wake(elapsed: string): string
	task.wake(buffer.readu32(buffer.fromstring(elapsed), 0))
	return frame()
end

local function tap(entry: Entry?, count: number, at: any)
	local taps = entry and entry.style.onTap
	if not entry or not taps then
		return
	end
	local waiting = entry.waiting
	if waiting then
		task.cancel(waiting)
		entry.waiting = nil
	end
	local turn = (count - 1) % taps.most + 1
	local action = taps[turn]
	local goesOn = false
	for more in taps do
		goesOn = goesOn or type(more) == "number" and more > turn
	end
	if not goesOn or not action then
		call(action, at)
		return
	end
	entry.waiting = task.run(function()
		task.wait(TAP_PAUSE)
		entry.waiting = nil
		call(action, at)
	end)
end

function runtime.receive(message: string): string
	local event = buffer.fromstring(message)
	local kind = buffer.readu8(event, 0)
	local id = buffer.readu32(event, 1)
	local entry = entries[id]
	local style = if entry then entry.style else {}
	if kind == 1 then
		tap(entry, buffer.readu8(event, 5), { x = buffer.readf32(event, 6), y = buffer.readf32(event, 10) })
	elseif kind == 2 then
		call(style.onPress, buffer.readu8(event, 5) == 1)
	elseif kind == 3 then
		call(style.onDrag and style.onDrag.action, readDrag(id, event))
	elseif kind == 11 then
		call(style.onResize, {
			x = buffer.readf32(event, 5),
			y = buffer.readf32(event, 9),
			width = buffer.readf32(event, 13),
			height = buffer.readf32(event, 17),
		})
	elseif kind == 12 then
		local place = { offset = buffer.readf32(event, 5), furthest = buffer.readf32(event, 9), phase = PACES[buffer.readu8(event, 13) + 1] }
		local before = entry and entry.pace or "idle"
		if entry then
			entry.pace = place.phase
		end
		if before ~= place.phase then
			call(style.onScrollPhase, place.phase, before)
		end
		call(style.onScroll, place)
	elseif kind == 15 then
		if entry then
			entry.heard = buffer.readu8(event, 5) == 1
		end
		call(style.onHeard, buffer.readu8(event, 5) == 1)
	elseif kind == 14 then
		call(style.onVisible, buffer.readu8(event, 5) == 1)
	elseif kind == 13 then
		call(style.onAdjust, buffer.readu8(event, 5) == 1)
	elseif kind == 10 then
		call(style.onRefresh)
	elseif kind == 8 then
		call(style.onLongPress)
	elseif kind == 9 then
		call(style.onPinch, readPinch(event))
	elseif kind == 4 then
		call(style.onText, string.sub(message, 6))
	elseif kind == 5 then
		call(style.onSubmit)
	elseif kind == 6 then
		call(style.onFocus, buffer.readu8(event, 5) == 1)
	elseif kind == 7 then
		local sizes = {}
		for at = 13, buffer.len(event) - 4, 4 do
			table.insert(sizes, buffer.readf32(event, at))
		end
		call(style.onRows, { offset = buffer.readf32(event, 5), viewport = buffer.readf32(event, 9), sizes = sizes })
	end
	return frame()
end

return runtime
