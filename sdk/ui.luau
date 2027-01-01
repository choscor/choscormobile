--!strict

local reactive = require("@choscor/reactive")

export type State<T> = reactive.State<T>
export type Computed<T> = reactive.Computed<T>
export type List<T> = reactive.List<T>

export type Color = "text" | "secondary" | "tertiary" | "accent" | "danger" | "warning" | "success"
	| "surface" | "background" | "separator" | "placeholder" | "white" | "black" | "clear"
	| { hex: string }
export type Font = "largeTitle" | "title" | "heading" | "body" | "callout" | "footnote" | "caption"
export type Align = "center" | "top" | "bottom" | "leading" | "trailing" | "topLeading" | "topTrailing"
	| "bottomLeading" | "bottomTrailing"
export type Insets = { top: number?, trailing: number?, bottom: number?, leading: number? }
export type ButtonStyle = "plain" | "filled" | "danger"

export type Child = View | false
export type Body = () -> View

export type View = {
	read kind: string,
	padding: (self: View, number | Insets) -> View,
	gap: (self: View, number) -> View,
	width: (self: View, number) -> View,
	height: (self: View, number) -> View,
	grow: (self: View, number?) -> View,
	background: (self: View, Color) -> View,
	corner: (self: View, number) -> View,
	font: (self: View, Font) -> View,
	color: (self: View, Color) -> View,
	align: (self: View, Align) -> View,
	style: (self: View, ButtonStyle) -> View,
	disabled: (self: View, boolean?) -> View,
	onTap: (self: View, () -> ()) -> View,
	id: (self: View, string | number) -> View,
}

local ui = {
	state = reactive.state,
	list = reactive.list,
	computed = reactive.computed,
	part = reactive.part,
	untracked = reactive.untracked,
}

local modifiers = {}

local viewRules = {
	__index = function(_: any, name: string)
		return modifiers[name] or error(`a view has no '{name}'`, 2)
	end,
}

local function newView(kind: string, children: { Child }?, text: string?): any
	return setmetatable({ kind = kind, style = {}, children = children or {}, text = text or false, key = false }, viewRules)
end

local function setter(name: string, expected: string, default: any?)
	modifiers[name] = function(view: any, value: any)
		if value == nil then
			value = default
		end
		if type(value) ~= expected then
			error(`{name} needs a {expected}, not a {type(value)}`, 2)
		end
		view.style[name] = value
		return view
	end
end

setter("gap", "number")
setter("width", "number")
setter("height", "number")
setter("grow", "number", 1)
setter("corner", "number")
setter("font", "string")
setter("align", "string")
setter("style", "string")
setter("disabled", "boolean", true)
setter("onTap", "function")

local function colorSetter(name: string)
	modifiers[name] = function(view: any, color: any)
		if type(color) ~= "string" and not (type(color) == "table" and type(color.hex) == "string") then
			error(`{name} needs a color name or \{ hex = "#RRGGBB" }`, 2)
		end
		view.style[name] = color
		return view
	end
end

colorSetter("background")
colorSetter("color")

function modifiers.padding(view: any, amount: any)
	if type(amount) == "number" then
		amount = { top = amount, trailing = amount, bottom = amount, leading = amount }
	elseif type(amount) ~= "table" then
		error("padding needs a number or a table of edges", 2)
	end
	view.style.padding = amount
	return view
end

function modifiers.id(view: any, key: any)
	if type(key) ~= "string" and type(key) ~= "number" then
		error("id needs a string or a number", 2)
	end
	view.key = key
	return view
end

function ui.Column(children: { Child }): View
	return newView("Column", children)
end

function ui.Row(children: { Child }): View
	return newView("Row", children)
end

function ui.Stack(children: { Child }): View
	return newView("Stack", children)
end

function ui.Text(text: string): View
	return newView("Text", nil, tostring(text))
end

function ui.Button(label: string, action: () -> ()): View
	return newView("Button", nil, tostring(label)):onTap(action)
end

function ui.Spacer(): View
	return newView("Spacer")
end

function ui.Group(children: { Child }): View
	return newView("Group", children)
end

function ui.Each<T>(items: { read T }, key: (T) -> string | number, row: (T) -> View): View
	local rows: { Child } = {}
	local seen: { [string | number]: true } = {}
	for index, item in items :: { any } do
		local name = key(item)
		if seen[name] then
			error(`two items have the key '{name}'`, 2)
		end
		seen[name] = true
		rows[index] = newView("Group", { row(item) }):id(name)
	end
	return newView("Group", rows)
end

function ui.component<P>(setup: (P) -> Body): (P) -> View
	return function(props: P): View
		if type(props) ~= "table" then
			error("a component takes one table of properties", 2)
		end
		local view = newView("Component")
		view.setup = setup
		view.props = props
		return view
	end
end

return ui
