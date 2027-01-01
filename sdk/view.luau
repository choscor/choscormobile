--!strict

local reactive = require("@choscormobile/reactive")
local task = require("@choscormobile/task")

export type Key<T> = { read name: string, read default: T }

local motion = require("@choscormobile/motion")

local view = {}

local modifiers: { [string]: (any, ...any) -> any } = {}

local viewRules = {
	__index = function(_: any, name: string)
		return modifiers[name] or error(`a view has no '{name}'`, 2)
	end,
}

function view.new(kind: string, children: { any }?): any
	return setmetatable({
		kind = kind,
		children = children or {},
		look = {},
		name = false,
		takes = false,
		provided = false,
		presents = false,
		layers = false,
		swipe = false,
		rowOptions = false,
		reports = false,
		reporting = false,
	}, viewRules)
end

function view.key<T>(name: string, default: T): Key<T>
	return table.freeze({ name = name, default = default })
end

function view.use<T>(key: Key<T>): T
	local scope: any = reactive.reader() or view.starting
	if not scope then
		error("use only works while a component or a screen is being described", 2)
	end
	return scope:use(key)
end

view.starting = nil :: any
view.effect = nil :: any
view.render = nil :: any
view.Overlay = nil :: any
view.disabledKey = view.key("disabled", false)
view.directionKey = view.key("direction", "leftToRight")

function view.styled(name: string, base: (any) -> any): (any, (any) -> any)
	local key = view.key(`{name} style`, base)
	return key, function(draw)
		if type(draw) ~= "function" then
			error(`a {name} style is a function that returns a view`, 2)
		end
		return table.freeze({ key = key, draw = draw })
	end
end

function view.component(setup: (any) -> () -> any, takes: { [string]: true }?): (any) -> any
	return function(props)
		if type(props) ~= "table" then
			error("a component takes one table of properties", 2)
		end
		local made = view.new("Component")
		made.setup = setup
		made.props = props
		made.takes = takes or false
		return made
	end
end

local function setter(name: string, expected: string, default: any?)
	modifiers[name] = function(self, value)
		if value == nil then
			value = default
		end
		if type(value) ~= expected then
			error(`{name} needs a {expected}, not a {type(value)}`, 2)
		end
		self.look[name] = value
		return self
	end
end

for _, name in { "gap", "width", "height", "opacity", "lineLimit" } do
	setter(name, "number")
end
setter("grow", "number", 1)
setter("align", "string")
setter("textAlign", "string")
setter("bold", "boolean", true)
for _, name in { "onPress", "onRefresh", "onResize", "onVisible", "onScroll", "onScrollPhase", "onAdjust", "onHeard", "onLongPress", "onPinch", "onSubmit", "onText" } do
	setter(name, "function")
end
setter("blocks", "boolean", true)

local function checkColor(name: string, color: any)
	if type(color) == "string" then
		return
	end
	if type(color) == "table" then
		if type(color.hex) == "string" or (type(color.light) == "string" and type(color.dark) == "string") then
			return
		end
		local opacity = color.opacity
		if type(opacity) == "number" and opacity >= 0 and opacity <= 1 then
			local base = color.color
			if type(base) == "string" or (type(base) == "table" and type(base.hex) == "string") then
				return
			end
		end
	end
	error(`{name} needs a color name or \{ hex = "#RRGGBB" }`, 3)
end

local function addLayer(self: any, depth: number, layer: any, align: string?)
	local layers = self.layers or {}
	local holder = view.new("Stack", { layer }):frame({ maxWidth = math.huge, maxHeight = math.huge }):align(align or "center")
	holder.look.layer = depth
	table.insert(layers, holder)
	self.layers = layers
	return self
end

function modifiers.overlay(self, layer, align)
	if type(layer) ~= "table" or not layer.kind then
		error("overlay needs a view", 2)
	end
	return addLayer(self, 2, layer, align)
end

function modifiers.corner(self, corner, least)
	self.look.followsCorner = nil
	if corner == "concentric" then
		if least ~= nil and type(least) ~= "number" then
			error("a concentric corner's least size is a number", 2)
		end
		self.look.followsCorner = least or 0
		self.look.corner = nil
		self.look.corners = nil
		return self
	end
	if type(corner) == "table" then
		self.look.corners = corner
		self.look.corner = math.max(corner.topLeading or 0, corner.topTrailing or 0, corner.bottomLeading or 0, corner.bottomTrailing or 0)
		return self
	elseif type(corner) ~= "number" then
		error(`corner needs a number, a table of corners or 'concentric', not a {type(corner)}`, 2)
	end
	self.look.corner = corner
	self.look.corners = nil
	return self
end

function modifiers.hitShape(self, shape, reach)
	if shape ~= "circle" and shape ~= "rectangle" then
		error("a view hears touches in a 'circle' or a 'rectangle'", 2)
	end
	self.look.hit = { round = shape == "circle", reach = reach or 0 }
	return self
end

function modifiers.gridSpan(self, columns)
	if type(columns) ~= "number" or columns < 1 or columns % 1 ~= 0 then
		error("gridSpan needs a whole number of columns", 2)
	end
	self.look.span = columns
	return self
end

local SPILLS: { [string]: number } = { top = 1, bottom = 2, leading = 4, trailing = 8 }

function modifiers.ignoreSafeArea(self, edge)
	local bits = if edge == nil then 15 else SPILLS[edge :: any]
	if not bits then
		error(`there is no edge '{edge}'`, 2)
	end
	self.look.spills = bit32.bor(self.look.spills or 0, bits)
	return self
end

function modifiers.safeAreaInset(self, edge, bar)
	if (edge ~= "top" and edge ~= "bottom") or type(bar) ~= "table" or not bar.kind then
		error("safeAreaInset needs 'top' or 'bottom', and a view", 2)
	end
	local layers = self.layers or {}
	local holder = view.new("Column", { bar }):frame({ maxWidth = math.huge })
	holder.look.layer = if edge == "top" then 4 else 5
	table.insert(layers, holder)
	self.layers = layers
	return self
end

function modifiers.systemBars(self, bars)
	if bars ~= nil and bars ~= "dark" and bars ~= "plain" then
		error("systemBars needs 'dark' or 'plain'", 2)
	end
	self.look.darkBars = bars == "dark" or nil
	return self
end

function modifiers.contentMargins(self, margins)
	self.look.margins = if type(margins) == "number" then { top = margins, bottom = margins, leading = margins, trailing = margins } else margins
	return self
end

function modifiers.mask(self, layer, align)
	if type(layer) ~= "table" or not layer.kind then
		error("mask needs a view", 2)
	end
	return addLayer(self, 3, layer, align)
end

local PLACES = {
	center = { 0.5, 0.5 },
	top = { 0.5, 0 },
	bottom = { 0.5, 1 },
	leading = { 0, 0.5 },
	trailing = { 1, 0.5 },
	topLeading = { 0, 0 },
	topTrailing = { 1, 0 },
	bottomLeading = { 0, 1 },
	bottomTrailing = { 1, 1 },
}

function view.place(name: any, usual: string): (number, number)
	local chosen = name or usual
	if type(chosen) == "table" then
		return chosen.x, chosen.y
	end
	local found = (PLACES :: any)[chosen]
	if not found then
		error(`there is no place '{chosen}'`, 3)
	end
	return found[1], found[2]
end

local function setEffect(self: any, name: string, value: any)
	local effects = table.clone(self.look.effects or {})
	effects[name] = value
	self.look.effects = effects
	return self
end

for _, name in { "blur", "brightness", "contrast", "saturation", "hueRotate" } do
	modifiers[name] = function(self, value)
		if type(value) ~= "number" or value ~= value then
			error(`{name} needs a number`, 2)
		end
		return setEffect(self, name, value)
	end
end

local AXES = { x = { 1, 0, 0 }, y = { 0, 1, 0 }, z = { 0, 0, 1 } }

local function finite(name: string, value: any): number
	if type(value) ~= "number" or value ~= value or math.abs(value) > 1e6 then
		error(`{name} needs numbers up to a million`, 3)
	end
	return value
end

function modifiers.rotate3d(self, degrees, axis, options)
	local along = if type(axis) == "table" then { axis.x or 0, axis.y or 0, axis.z or 0 } else (AXES :: any)[axis]
	if not along then
		error("rotate3d turns around x, y, z or a table of them", 2)
	end
	options = options or {}
	local x, y = view.place(options.anchor, "center")
	local tilt = { degrees, along[1], along[2], along[3], x, y, options.depth or 0, options.perspective or 1 }
	for _, number in tilt do
		finite("rotate3d", number)
	end
	if tilt[8] < 0 then
		error("the perspective of rotate3d can't be below 0", 2)
	end
	return setEffect(self, "tilt", tilt)
end

function modifiers.transform(self, rows)
	local cells = {}
	for row = 1, 3 do
		local cellsOfRow = if type(rows) == "table" then rows[row] or (row == 3 and { 0, 0, 1 }) else nil
		if type(cellsOfRow) ~= "table" or #cellsOfRow ~= 3 then
			error("transform needs two or three rows of three numbers", 2)
		end
		for _, number in cellsOfRow do
			table.insert(cells, finite("transform", number))
		end
	end
	return setEffect(self, "transform", cells)
end

function modifiers.invert(self, isInverted)
	return setEffect(self, "invert", isInverted ~= false)
end

function modifiers.multiply(self, color)
	checkColor("multiply", color)
	return setEffect(self, "multiply", color)
end

function modifiers.blend(self, mode)
	if type(mode) ~= "string" then
		error("blend needs the name of a blending", 2)
	end
	return setEffect(self, "blend", mode)
end

function modifiers.flatten(self)
	return setEffect(self, "flat", true)
end

for _, name in { "background", "color", "tint" } do
	modifiers[name] = function(self, color, align)
		if name == "background" and type(color) == "table" and color.kind then
			return addLayer(self, 1, color, align)
		elseif name == "background" and type(color) == "table" and color.stops then
			self.look.gradient = color
			return self
		elseif name == "background" and type(color) == "table" and color.material then
			self.look.material = color.material
			return self
		end
		checkColor(name, color)
		self.look[name] = color
		return self
	end
end

function modifiers.border(self, color, width)
	checkColor("border", color)
	self.look.border = { color = color, width = width or 1 }
	return self
end

function modifiers.font(self, font)
	if type(font) ~= "string" and type(font) ~= "number" then
		error("font needs a name or a size", 2)
	end
	self.look.font = font
	return self
end

local EDGES: { [string]: boolean } = { top = true, trailing = true, bottom = true, leading = true }
local LENGTHS: { [string]: boolean } = { width = true, height = true, minWidth = true, maxWidth = true, minHeight = true, maxHeight = true, align = true }

local function checkNames(name: string, given: any, known: { [string]: boolean })
	for key in given do
		if not known[key] then
			error(`{name} has no '{key}'`, 3)
		end
	end
end

function modifiers.padding(self, amount)
	if type(amount) == "number" then
		amount = { top = amount, trailing = amount, bottom = amount, leading = amount }
	elseif type(amount) ~= "table" then
		error("padding needs a number or a table of edges", 2)
	else
		checkNames("padding", amount, EDGES)
	end
	self.look.padding = amount
	return self
end

function modifiers.frame(self, frame)
	if type(frame) ~= "table" then
		error("frame needs a table of sizes", 2)
	end
	checkNames("frame", frame, LENGTHS)
	self.look.frame = frame
	if frame.width then
		self.look.width = frame.width
	end
	if frame.height then
		self.look.height = frame.height
	end
	if frame.align then
		self.look.align = frame.align
	end
	return self
end

function modifiers.disabled(self, disabled)
	local value = disabled ~= false
	self.look.disabled = value
	return if value then self:provide(view.disabledKey, true) else self
end

function modifiers.id(self, id)
	if type(id) ~= "string" and type(id) ~= "number" then
		error("id needs a string or a number", 2)
	end
	self.name = id
	return self
end

function modifiers.provide(self, key, value)
	local provided = self.provided or {}
	provided[key] = value
	self.provided = provided
	return self
end

function modifiers.style(self, style)
	if type(style) ~= "table" or not style.key then
		error("style needs a style, such as one made with ui.ButtonStyle", 2)
	end
	return self:provide(style.key, style.draw)
end

function modifiers.apply(self, change)
	return change(self)
end

for _, name in { "onAppear", "onDisappear" } do
	modifiers[name] = function(self, action)
		if type(action) ~= "function" then
			error(`{name} needs a function`, 2)
		end
		local before: any = self.look[name]
		self.look[name] = if before
			then function()
				task.run(before)
				action()
			end
			else action
		return self
	end
end

function modifiers.onChange(self, value, action)
	if type(action) ~= "function" then
		error("onChange needs a value and an action", 2)
	end
	local changes = self.look.onChange or {}
	table.insert(changes, { value = value, action = action })
	self.look.onChange = changes
	return self
end

function modifiers.onTap(self, action, count)
	local taps = count or 1
	if type(action) ~= "function" or taps < 1 or taps % 1 ~= 0 then
		error("onTap needs a function, and can take how many taps it waits for", 2)
	end
	local all = self.look.onTap or { most = 1 }
	all[taps] = action
	all.most = math.max(all.most, taps)
	self.look.onTap = all
	return self
end

function modifiers.touches(self, order)
	if order ~= "first" and order ~= "along" and order ~= "usual" then
		error("a view hears touches 'first', 'along' with what is inside it, or the 'usual' way", 2)
	end
	self.look.touches = order
	return self
end

function modifiers.task(self, action, id)
	if type(action) ~= "function" then
		error("task needs a function", 2)
	end
	self.look.task = { action = action, id = id }
	return self
end

function modifiers.report(self, key, value)
	if type(key) ~= "table" or key.name == nil then
		error("report needs a ui.key and a value", 2)
	end
	local reports = self.reports or {}
	reports[key] = value
	self.reports = reports
	return self
end

function modifiers.onReport(self, key, action)
	if type(key) ~= "table" or type(action) ~= "function" then
		error("onReport needs a ui.key and a function", 2)
	end
	local reporting = self.reporting or {}
	reporting[key] = action
	self.reporting = reporting
	return self
end

function modifiers.onDrag(self, action, along)
	local direction = along or "any"
	if type(action) ~= "function" then
		error("onDrag needs a function", 2)
	elseif direction ~= "any" and direction ~= "horizontal" and direction ~= "vertical" and direction ~= "held" then
		error("a drag goes 'horizontal', 'vertical', 'held' or 'any' way", 2)
	end
	self.look.onDrag = { action = action, along = direction }
	return self
end

type Pose = { acrossShare: number, downShare: number, x: number, y: number, scale: number, opacity: number, blur: number }

local EDGES: { [string]: { number } } = { leading = { -1, 0 }, trailing = { 1, 0 }, top = { 0, -1 }, bottom = { 0, 1 } }
local POSES: { [string]: any } = {
	none = {},
	fade = { opacity = 0 },
	leading = { edge = "leading" },
	trailing = { edge = "trailing" },
	top = { edge = "top" },
	bottom = { edge = "bottom" },
	scale = { scale = 0.85, opacity = 0 },
	blur = { blur = 8, scale = 0.95, opacity = 0 },
}
local PAIRS: { [string]: any } = {
	slide = { enter = "leading", leave = "trailing" },
	push = { enter = "trailing", leave = "leading" },
}

local function readPose(pose: any): Pose
	local given = if type(pose) == "string" then POSES[pose] else pose
	if type(given) ~= "table" then
		error(`there is no transition '{pose}'`, 3)
	end
	local all: Pose = { acrossShare = 0, downShare = 0, x = given.x or 0, y = given.y or 0, scale = given.scale or 1, opacity = given.opacity or 1, blur = given.blur or 0 }
	if given.edge then
		local share = EDGES[given.edge] or error(`there is no edge '{given.edge}'`, 3)
		all.acrossShare, all.downShare = share[1], share[2]
	end
	for _, part in ipairs(given) do
		local other = readPose(part)
		all.acrossShare += other.acrossShare
		all.downShare += other.downShare
		all.x += other.x
		all.y += other.y
		all.scale *= other.scale
		all.opacity *= other.opacity
		all.blur += other.blur
	end
	return all
end

function modifiers.transition(self, pose, curve)
	local given: any = if type(pose) == "string" then PAIRS[pose] or pose else pose
	local both = if type(given) == "table" and (given.enter or given.leave) then given else { enter = given, leave = given }
	self.look.transition = {
		enter = readPose(both.enter or "none"),
		leave = readPose(both.leave or "none"),
		curve = motion.read(curve),
	}
	return self
end

local SWAPS: { [string]: any } = {
	none = false,
	fade = { "fade", "fade" },
	number = { { opacity = 0, edge = "bottom" }, { opacity = 0, edge = "top" } },
	countdown = { { opacity = 0, edge = "top" }, { opacity = 0, edge = "bottom" } },
	symbol = { { opacity = 0, scale = 0.4 }, { opacity = 0, scale = 0.4 } },
}

function modifiers.contentTransition(self, name)
	local swap = if type(name) == "string" then SWAPS[name] else { name.enter or "none", name.leave or "none" }
	if swap == nil then
		error(`there is no content transition '{name}'`, 2)
	end
	self.look.swap = if swap then { readPose(swap[1]), readPose(swap[2]) } else nil
	return self
end

function modifiers.scrollTransition(self, pose)
	local both = if type(pose) == "table" and (pose.before or pose.after) then pose else { before = pose, after = pose }
	self.look.near = { readPose(both.before or "none"), readPose(both.after or "none") }
	return self
end

function modifiers.shared(self, name)
	if type(name) ~= "string" and type(name) ~= "number" then
		error("shared needs a name that only one view on the screen has", 2)
	end
	self.look.shared = name
	return self
end

function modifiers.animate(self, curve, value)
	self.look.animate = { curve = motion.read(curve), value = value }
	return self
end

function modifiers.offset(self, x, y)
	if type(x) ~= "number" or type(y) ~= "number" then
		error("offset needs two numbers", 2)
	end
	self.look.offset = { x = x, y = y }
	return self
end

function modifiers.position(self, x, y)
	if type(x) ~= "number" or type(y) ~= "number" then
		error("position needs two numbers", 2)
	end
	self.look.spot = { x = x, y = y }
	return self
end

function modifiers.textSize(self, sizes)
	local given: any = if type(sizes) == "number" then { min = sizes, max = sizes } else sizes
	local least, most = given.min or 0.5, given.max or 4
	if type(least) ~= "number" or type(most) ~= "number" or least > most or least < 0.5 or most > 4 then
		error("textSize needs a number from 0.5 to 4, or a min and a max", 2)
	end
	self.look.textSizes = { min = least, max = most }
	return self
end

local WEIGHTS: { [string]: boolean } = {
	thin = false,
	light = false,
	regular = false,
	medium = false,
	semibold = true,
	bold = true,
	heavy = true,
	black = true,
}

function modifiers.weight(self, name: string)
	if WEIGHTS[name] == nil then
		error(`there is no weight '{name}'`, 2)
	end
	self.look.bold = WEIGHTS[name]
	return self
end

setter("scale", "number")
setter("rotation", "number")
setter("hidden", "boolean", true)
setter("redacted", "boolean", true)
setter("selectable", "boolean", true)
setter("snaps", "string")
setter("pinned", "boolean", true)
setter("underline", "boolean", true)
setter("italic", "boolean", true)
setter("strikethrough", "boolean", true)
setter("evenDigits", "boolean", true)
setter("lineSpacing", "number")
setter("letterSpacing", "number")
setter("shrinkText", "number")
setter("truncate", "string")
setter("textCase", "string")
setter("touchable", "boolean")
setter("layoutPriority", "number")
setter("zIndex", "number")

function modifiers.aspectRatio(self, ratio, mode)
	if type(ratio) ~= "number" or ratio < 0.01 or ratio > 100 then
		error("aspectRatio needs width divided by height", 2)
	end
	self.look.aspectRatio = { ratio = ratio, covers = mode == "fill" }
	return self
end

function modifiers.describe(self, words)
	if type(words) ~= "table" then
		error("describe needs a table, such as { label = \"Play\" }", 2)
	end
	local all = table.clone(self.look.describe or {})
	for name, value in words do
		all[name] = value
	end
	self.look.describe = all
	return self
end

function modifiers.language(self, code)
	if type(code) ~= "string" or not string.match(code, "^%l%l$") then
		error("language needs two small letters, such as 'vi'", 2)
	end
	return self:describe({ language = code })
end

function modifiers.screenReaderFocus(self, state)
	if type(state) ~= "table" or type(state.value) ~= "boolean" then
		error("screenReaderFocus needs a state that holds true or false", 2)
	end
	self.look.wantsReader = state.value
	return self:onHeard(function(on)
		state.value = on
	end)
end

function modifiers.focusable(self, on)
	local isState = type(on) == "table" and type(on.value) == "boolean"
	if on ~= nil and type(on) ~= "boolean" and not isState then
		error("focusable needs true, false, or a state that holds one of them", 2)
	end
	self.look.focusable = on ~= false
	if isState then
		self.look.focused = on.value
		self.look.onFocus = function(now)
			on.value = now
		end
	end
	return self
end

function modifiers.fixedSize(self, axis)
	self.look.fixedSize = { across = axis ~= "vertical", down = axis ~= "horizontal" }
	return self
end

local SCROLL_OPTIONS = {
	start = { top = true, bottom = true },
	enabled = { [true] = true, [false] = true },
	keyboard = { stays = true, closes = true },
	bars = { [true] = true, [false] = true },
}

function modifiers.scroll(self, options)
	for name, value in options do
		local choices = (SCROLL_OPTIONS :: any)[name]
		if not choices or not choices[value] then
			error(`scroll can't have {name} = {value}`, 2)
		end
	end
	self.look.scroll = options
	return self
end

function modifiers.scroller(self, scroller)
	if type(scroller) ~= "table" or not scroller.jump then
		error("scroller needs a ui.scroller()", 2)
	end
	self.look.scroller = scroller.jump.value or nil
	return self
end
setter("clip", "boolean", true)
setter("theme", "string")
setter("flipsWithDirection", "boolean", true)

function modifiers.direction(self, name)
	if name ~= "leftToRight" and name ~= "rightToLeft" then
		error("a direction is 'leftToRight' or 'rightToLeft'", 2)
	end
	self.look.direction = name
	return self:provide(view.directionKey, name)
end

function modifiers.shadow(self, radius, options)
	if type(radius) ~= "number" or radius < 0 then
		error("shadow needs a radius", 2)
	end
	local given: any = options or {}
	local color = given.color or { color = "black", opacity = 0.3 }
	checkColor("shadow", color)
	self.look.shadow = { radius = radius, color = color, x = given.x or 0, y = given.y or 0 }
	return self
end

function modifiers.present(self, overlay)
	local presents = self.presents or {}
	table.insert(presents, { view = overlay, before = table.clone(self.look) })
	self.presents = presents
	return self
end

view.modifiers = modifiers

return view
