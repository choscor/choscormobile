--!strict

local controls = require("@choscormobile/controls") :: any
local env = require("@choscormobile/env")
local reactive = require("@choscormobile/reactive")
local view = require("@choscormobile/view")
local words = require("@choscormobile/words")

local menus = {}
local styled = view.styled
local component = view.component
local modifiers = view.modifiers
local WHOLE = { maxWidth = math.huge, maxHeight = math.huge }
local FILL = { maxWidth = math.huge }
local WIDTH = 220
local MARGIN = 8

local menuKey, MenuStyle = styled("menu", function(parts)
	local anchor = parts.anchor
	local below = anchor.y + anchor.height + MARGIN
	local opensUp = below > env.values.height * 0.6
	local left = math.clamp(anchor.x, MARGIN, math.max(env.values.width - WIDTH - MARGIN, MARGIN))
	local lines = {}
	local flips = opensUp and parts.nearestFirst
	for place = 1, #parts.items do
		local index = if flips then #parts.items - place + 1 else place
		local item = parts.items[index]
		lines[place] = controls.Group({ item }):id(index)
	end
	local content = controls
		.Column(lines)
		:align("leading")
		:width(WIDTH)
		:padding({ leading = 12, trailing = 12 })
		:background("background")
		:border("separator")
		:blocks()
		:onTap(function() end)
		:transition("fade", "snappy")
	return controls
		.Stack({
			controls.Stack({}):frame(WHOLE):onTap(parts.close),
			if opensUp
				then content:offset(left, anchor.y - MARGIN - env.values.height)
				else content:offset(left, below),
		})
		:frame(WHOLE)
		:align(if opensUp then "bottomLeading" else "topLeading")
end)
menus.MenuStyle = MenuStyle

local function buttons(actions: { any }, close: () -> ()): { any }
	local made = {}
	for index, action in actions do
		local icon = if action.icon then controls.Icon(action.icon) else false
		made[index] = controls
			.Button(
				controls.Row({ controls.Text(action.label), controls.Spacer(), icon }):gap(8):frame(FILL):height(44),
				function()
					if not action.keepOpen then
						close()
					end
					if action.run then
						action.run()
					end
				end,
				{ role = action.role }
			)
			:disabled(action.disabled or false)
	end
	return made
end

local Popup = component(function(props)
	return function()
		return view.use(menuKey)({
			items = buttons(props.actions, props.close),
			anchor = props.anchor(),
			close = props.close,
			nearestFirst = props.nearestFirst,
		})
	end
end)

local function presentMenu(made: any, shown: any, anchor: any, actions: { any }, options: any): any
	return made
		:onResize(function(area)
			anchor.area = area
		end)
		:present(view.Overlay({
			shown = shown,
			draw = function(close)
				return Popup({
					actions = actions,
					nearestFirst = options.nearestFirst or false,
					close = close,
					anchor = function()
						return anchor.area
					end,
				})
			end,
		}))
end

local Menu = component(function(props)
	local shown = reactive.state(false)
	local anchor = { area = { x = 0, y = 0, width = 0, height = 0 } }
	return function()
		local label = props.label
		if props.options.indicator then
			label = controls.Row({ if type(label) == "string" then controls.Text(label) else label, controls.Icon("down") }):gap(4)
		end
		local button = controls.Button(label, function()
			shown.value = true
		end)
		return presentMenu(controls.Stack({ button }), shown, anchor, props.actions, props.options)
	end
end)

function menus.Menu(label: any, actions: { any }, options: any): any
	return Menu({ label = label, actions = actions, options = options or {} })
end

local ContextMenu = component(function(props)
	local shown = reactive.state(false)
	local anchor = { area = { x = 0, y = 0, width = 0, height = 0 } }
	return function()
		local made = controls.Stack({ props.content }):onLongPress(function()
			shown.value = true
		end)
		return presentMenu(made, shown, anchor, props.actions, {})
	end
end)

function modifiers.contextMenu(self, actions)
	if type(actions) ~= "table" then
		error("contextMenu needs a list of actions", 2)
	end
	return ContextMenu({ content = self, actions = actions })
end

local popoverKey, PopoverStyle = styled("popover", function(parts)
	local anchor = parts.anchor
	local middle = anchor.x + anchor.width / 2 - env.values.width / 2
	local content = controls
		.Stack({ parts.content })
		:padding(12)
		:background("background")
		:border("separator")
		:blocks()
		:onTap(function() end)
		:transition("fade", "snappy")
	local opensUp = anchor.y + anchor.height > env.values.height * 0.6
	return controls
		.Stack({
			controls.Stack({}):frame(WHOLE):onTap(parts.close),
			if opensUp
				then content:offset(middle, anchor.y - MARGIN - env.values.height)
				else content:offset(middle, anchor.y + anchor.height + MARGIN),
		})
		:frame(WHOLE)
		:align(if opensUp then "bottom" else "top")
end)
menus.PopoverStyle = PopoverStyle

local PopoverPanel = component(function(props)
	return function()
		return view.use(popoverKey)({ content = props.content(), anchor = props.anchor(), close = props.close })
	end
end)

local Popover = component(function(props)
	local area = { x = 0, y = 0, width = 0, height = 0 }
	return function()
		return controls
			.Stack({ props.view })
			:onResize(function(now)
				area = now
			end)
			:present(view.Overlay({
				shown = props.shown,
				draw = function(close)
					return PopoverPanel({
						content = props.content,
						close = close,
						anchor = function()
							return area
						end,
					})
				end,
			}))
	end
end)

function modifiers.popover(self, shown, content)
	if type(content) ~= "function" then
		error("popover needs a state and a function that returns a view", 2)
	end
	return Popover({ view = self, shown = shown, content = content })
end

local choicesKey, ChoicesStyle = styled("choices", function(parts)
	local lines = {
		parts.title and parts.title:font("footnote"),
		parts.message and parts.message:font("footnote"),
	}
	for index, item in parts.items do
		lines[index + 2] = controls.Group({ item }):id(index)
	end
	return controls
		.Stack({
			controls.Stack({}):frame(WHOLE):background({ hex = "#00000066" }):onTap(parts.close):transition("fade"),
			controls
				.Column(lines)
				:frame(FILL)
				:padding(16)
				:background("background")
				:blocks()
				:onTap(function() end)
				:transition("bottom"),
		})
		:frame(WHOLE)
		:align("bottom")
end)
menus.ChoicesStyle = ChoicesStyle

local Choices = component(function(props)
	return function()
		local options = props.options
		local actions = table.clone(options.actions)
		if options.cancel ~= false then
			table.insert(actions, { label = options.cancel or words("Cancel") })
		end
		return view.use(choicesKey)({
			title = options.title and controls.Text(options.title),
			message = options.message and controls.Text(options.message),
			items = buttons(actions, props.close),
			close = props.close,
		})
	end
end)

function modifiers.choices(self, shown, options)
	if type(options) ~= "table" or type(options.actions) ~= "table" then
		error("choices needs a list of actions", 2)
	end
	return self:present(view.Overlay({
		shown = shown,
		draw = function(close)
			return Choices({ options = options, close = close })
		end,
	}))
end

return menus
