--!strict

local reactive = require("@choscor/reactive")

type Scope = reactive.Reader & {
	setup: any,
	body: () -> any,
	tree: any,
	props: any,
	children: { [string]: Scope },
	dirty: boolean,
	visit: number,
}

local KINDS = { Column = 1, Row = 2, Stack = 3, Text = 4, Button = 5, Spacer = 6 }

local function places(names: { string }): { [string]: number }
	local found = {}
	for index, name in names do
		found[name] = index - 1
	end
	return found
end

local FONTS = places({ "largeTitle", "title", "heading", "body", "callout", "footnote", "caption" })
local LOOKS = places({ "plain", "filled", "danger" })
local ALIGNS = places({
	"center", "top", "bottom", "leading", "trailing", "topLeading", "topTrailing", "bottomLeading", "bottomTrailing",
})
local COLORS = places({
	"text", "secondary", "tertiary", "accent", "danger", "warning", "success", "surface", "background",
	"separator", "placeholder", "white", "black", "clear",
})

local bytes = buffer.create(4096)
local length = 0
local actions: { [number]: (() -> ())? } = {}
local root: Scope? = nil
local visit = 0
local stale = true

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

local function writeColor(color: any)
	if type(color) == "string" then
		writeByte(0)
		writeByte(COLORS[color] or error(`there is no color '{color}'`, 0))
		return
	end
	local digits = string.match(color.hex, "^#(%x+)$")
	if not digits or (#digits ~= 6 and #digits ~= 8) then
		error(`'{color.hex}' is not a color like #RRGGBB or #RRGGBBAA`, 0)
	end
	local opacity = if #digits == 8 then string.sub(digits, 7) else "ff"
	writeByte(1)
	writeWhole(tonumber(opacity .. string.sub(digits, 1, 6), 16) :: number)
end

local function choice(property: number, choices: { [string]: number }, name: string)
	return function(value: string)
		writeByte(property)
		writeByte(choices[value] or error(`there is no {name} '{value}'`, 0))
	end
end

local function measure(property: number)
	return function(value: number)
		writeByte(property)
		writeLength(value)
	end
end

local function paint(property: number)
	return function(value: any)
		writeByte(property)
		writeColor(value)
	end
end

local writers: { [string]: (any) -> () } = {
	padding = function(value)
		writeByte(1)
		writeLength(value.top or 0)
		writeLength(value.trailing or 0)
		writeLength(value.bottom or 0)
		writeLength(value.leading or 0)
	end,
	gap = measure(2),
	width = measure(3),
	height = measure(4),
	grow = measure(5),
	background = paint(6),
	corner = measure(7),
	font = choice(8, FONTS, "font"),
	color = paint(9),
	align = choice(10, ALIGNS, "alignment"),
	onTap = function(action)
		table.insert(actions, action)
		writeByte(11)
		writeWhole(#actions)
	end,
	disabled = function(value)
		writeByte(12)
		writeByte(if value then 1 else 0)
	end,
	style = choice(13, LOOKS, "button style"),
}

local function invalidate(scope: any)
	scope.dirty = true
	stale = true
end

local function newScope(setup: any, props: any): Scope
	local scope: any = {
		sources = {},
		invalidate = invalidate,
		setup = setup,
		props = props,
		children = {},
		dirty = true,
		tree = false,
		visit = 0,
	}
	return scope
end

local function dispose(scope: Scope)
	reactive.forget(scope)
	for _, child in scope.children do
		dispose(child)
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

local writeViews: (view: any, scope: Scope, path: string) -> number

local function writeScope(scope: Scope, path: string): number
	if scope.dirty then
		scope.tree = reactive.watch(scope, scope.body)
		scope.dirty = false
	end
	if type(scope.tree) ~= "table" or not scope.tree.kind then
		error("a body must return a view", 0)
	end
	local count = writeViews(scope.tree, scope, path)
	for key, child in scope.children do
		if child.visit ~= visit then
			dispose(child)
			scope.children[key] = nil
		end
	end
	return count
end

local function writeComponent(view: any, scope: Scope, path: string): number
	local child = scope.children[path]
	if child and child.visit == visit then
		error(`two views have the id '{view.key}'`, 0)
	end
	if child and child.setup ~= view.setup then
		dispose(child)
		child = nil :: any
	end
	if child then
		updateProps(child.props, view.props)
	else
		child = newScope(view.setup, newProps(view.props))
		child.body = view.setup(child.props)
		scope.children[path] = child
	end
	child.visit = visit
	return writeScope(child, "")
end

local function writeChildren(view: any, scope: Scope, path: string): number
	local count = 0
	for index, child in view.children do
		if child then
			if type(child) ~= "table" or not child.kind then
				error(`{view.kind} can only hold views, not a {type(child)}`, 0)
			end
			local place = if child.key then `{path}/{type(child.key)}:{child.key}` else `{path}/{index}`
			count += writeViews(child, scope, place)
		end
	end
	return count
end

function writeViews(view: any, scope: Scope, path: string): number
	if view.kind == "Component" then
		return writeComponent(view, scope, path)
	elseif view.kind == "Group" then
		return writeChildren(view, scope, path)
	end
	writeByte(KINDS[view.kind])
	if view.text then
		writeText(view.text)
	end
	local properties = reserve(1)
	local count = 0
	for name, value in view.style do
		writers[name](value)
		count += 1
	end
	buffer.writeu8(bytes, properties, count)
	local children = reserve(4)
	local written = writeChildren(view, scope, path)
	buffer.writeu32(bytes, children, written)
	return 1
end

local runtime = {}

function runtime.start(): string
	local load: any = require
	local setup: () -> any = load("app")
	if type(setup :: any) ~= "function" then
		error("an app must return a function", 0)
	end
	local scope = newScope(setup, nil)
	scope.body = setup()
	root = scope
	return runtime.frame()
end

function runtime.frame(): string
	local scope = root
	if not stale or not scope then
		return ""
	end
	stale = false
	visit += 1
	length = 0
	table.clear(actions)
	writeByte(KINDS.Stack)
	writeByte(0)
	local children = reserve(4)
	local written = writeScope(scope, "")
	buffer.writeu32(bytes, children, written)
	return buffer.readstring(bytes, 0, length)
end

function runtime.tap(action: number): string
	local run = actions[action]
	if run then
		run()
	end
	return runtime.frame()
end

return runtime
