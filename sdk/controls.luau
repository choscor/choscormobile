--!strict

local drawing = require("@choscormobile/drawing")
local reactive = require("@choscormobile/reactive")
local env = require("@choscormobile/env")
local motion = require("@choscormobile/motion")
local system = require("@choscormobile/system") :: any
local task = require("@choscormobile/task")
local view = require("@choscormobile/view")
local words = require("@choscormobile/words")

type Drag = { at: { x: number, y: number }, size: { width: number, height: number } }

local controls = {}
local new = view.new
local component = view.component
local styled = view.styled
local modifiers = view.modifiers

local FILL = { maxWidth = math.huge }
local WHOLE = { maxWidth = math.huge, maxHeight = math.huge }
local FADED = 0.4

local function text(words: any): any
	if type(words) ~= "table" then
		local made = new("Text")
		made.text = tostring(words)
		return made
	end
	local parts = {}
	for index, part in words do
		if type(part) == "table" and part.kind ~= "Text" then
			error("a text can only hold words and other texts", 2)
		end
		parts[index] = if type(part) == "table" then part else text(part)
	end
	local made = new("Text", parts)
	made.text = ""
	return made
end

local function icon(name: string): any
	local made = new("Icon")
	made.text = name
	return made
end

controls.env = env.values

function controls.Empty(): any
	return new("Group", {})
end

local SHARES = { top = 0, leading = 0, center = 0.5, bottom = 1, trailing = 1 }

function controls.scroller(): any
	local jump: any = reactive.state(false)
	local number = 0
	local function go(target: any)
		number += 1
		target.number = number
		target.glides = motion.pending ~= nil
		jump.value = target
	end
	return {
		jump = jump,
		scrollTo = function(_, id: any, place: string?)
			go({ id = id, share = (SHARES :: any)[place or "top"] or 0 })
		end,
		scrollToOffset = function(_, offset: number)
			go({ offset = math.max(offset, 0) })
		end,
	}
end

function controls.Picture(name: string, options: any): any
	local given = options or {}
	local made = new("Picture")
	made.text = tostring(name)
	made.fit = given.fit or "natural"
	made.density = given.density or 1
	return made
end

local function spacer(): any
	return new("Spacer")
end

local function row(children: { any }): any
	return new("Row", children)
end

local function column(children: { any }): any
	return new("Column", children)
end

local function stack(children: { any }): any
	return new("Stack", children)
end

local labelsKey = view.key("labels", true)
local sizeKey = view.key("control size", "usual")
local editingKey = view.key("editing", false :: any)
local linkKey = view.key("open link", function(_: string): boolean?
	return false
end)
local pageKey = view.key("page transition", "trailing" :: any)
local backKey = view.key("back", false :: any)
controls.pageKey, controls.backKey, controls.linkKey = pageKey, backKey, linkKey

local function asView(label: any): any
	return if type(label) == "table" then label else text(label)
end

local function labelled(label: any): any
	return if view.use(labelsKey) then asView(label) else new("Group", {})
end
controls.labelled = labelled

local function unseen(label: any): string?
	return if type(label) == "string" and not view.use(labelsKey) then label else nil
end

function modifiers.labels(self, isShown)
	return self:provide(labelsKey, isShown ~= false)
end

local SIZES: { [string]: string } = { small = "footnote", usual = "body", large = "heading" }

function modifiers.controlSize(self, size)
	if not SIZES[size] then
		error(`there is no control size '{size}'`, 2)
	end
	return self:provide(sizeKey, size)
end

function modifiers.editing(self, editing)
	return self:provide(editingKey, editing)
end

function modifiers.onOpenLink(self, action)
	if type(action) ~= "function" then
		error("onOpenLink needs a function that gets the address", 2)
	end
	return self:provide(linkKey, action)
end

function modifiers.pageTransition(self, transition)
	return self:provide(pageKey, transition)
end

local Measured = component(function(props)
	local size: any = reactive.state(false)
	return function()
		local known = size.value
		local made = stack({}):frame(WHOLE)
		if known then
			made:overlay(props.draw(known))
		end
		return made:onResize(function(area)
			local before = size.value
			if not before or before.width ~= area.width or before.height ~= area.height then
				size.value = table.freeze({ width = area.width, height = area.height })
			end
		end)
	end
end)

function controls.Measured(draw: (any) -> any): any
	if type(draw) ~= "function" then
		error("Measured needs a function that gets a size and returns a view", 2)
	end
	return Measured({ draw = draw })
end

for name, make in drawing :: any do
	(controls :: any)[name] = make
end

controls.Text = text
controls.animate = motion.animate
controls.wait = task.wait
controls.withoutAnimation = motion.withoutAnimation
controls.task = task.start
controls.Spacer = spacer
controls.Row = row
controls.Column = column
controls.Stack = stack

function controls.FitFirst(first: any, children: { any }?): any
	local made = new("First", children or first)
	made.axis = if children then first else "both"
	return made
end

function modifiers.bar(self, side, content)
	if type(content) ~= "table" or (side ~= "top" and side ~= "bottom") then
		error("bar needs 'top' or 'bottom' and a view", 2)
	end
	local main = stack({ self }):frame(WHOLE):grow()
	return column(if side == "top" then { content, main } else { main, content }):frame(WHOLE)
end

function modifiers.badge(self, value)
	if value == nil or value == 0 or value == "" then
		return self
	end
	local mark = text(value):color("secondary")
	local made = row({ self, spacer(), mark }):gap(8):frame(FILL):describe({ value = value })
	made.swipe, made.rowOptions = self.swipe, self.rowOptions
	return made
end

function controls.Group(children: { any }): any
	return new("Group", children)
end

local labelKey, LabelStyle = styled("label", function(parts)
	return row({ parts.icon, parts.title }):gap(8)
end)
controls.LabelStyle = LabelStyle

local Label = component(function(props)
	return function()
		return view.use(labelKey)({ title = text(props.title), icon = icon(props.icon) })
	end
end)

function controls.Label(title: string, name: string): any
	return Label({ title = title, icon = name })
end

local ICON_SIZES: { [string]: number } = { small = 0.75, medium = 1, large = 1.3 }
local ICON_FRAMES: { [string]: boolean } = { none = true, circle = true, square = true, slash = true }
local iconStyleKey = view.key("icon style", { size = "medium", variant = "none" } :: any)

local StyledIcon = component(function(props)
	return function()
		local style = view.use(iconStyleKey)
		local made = icon(props.name)
		made.look.swap = props.swap
		if style.size ~= "medium" then
			made:scale(ICON_SIZES[style.size])
		end
		if style.variant == "none" then
			return made
		elseif style.variant == "slash" then
			return made:overlay(stack({}):width(1.5):frame({ maxHeight = math.huge }):background("text"):rotation(45))
		end
		return stack({ made }):padding(6):border("text"):corner(if style.variant == "circle" then 1000 else 4)
	end
end, { swap = true })

function controls.Icon(name: string): any
	return StyledIcon({ name = name })
end

function modifiers.iconStyle(self, options)
	local style = { size = options.size or "medium", variant = options.variant or "none" }
	if not ICON_SIZES[style.size] or not ICON_FRAMES[style.variant] then
		error("an icon is 'small', 'medium' or 'large', with a 'circle', a 'square', a 'slash' or 'none'", 2)
	end
	return self:provide(iconStyleKey, style)
end

local borderShapeKey = view.key("border shape", false :: any)

function modifiers.borderShape(self, shape)
	if type(shape) ~= "number" and shape ~= "capsule" and shape ~= "rectangle" then
		error("a button's border is a 'capsule', a 'rectangle' or a corner size", 2)
	end
	return self:provide(borderShapeKey, if shape == "capsule" then 1000 elseif shape == "rectangle" then 0 else shape)
end

function modifiers.gridAlign(self, align)
	return stack({ self }):frame(WHOLE):align(align)
end

function modifiers.baseline(self, up: number)
	return stack({ self }):offset(0, -up)
end

local FIRST_REPEAT, NEXT_REPEAT = 0.4, 0.1
local repeatKey = view.key("repeats", false)

function modifiers.repeats(self, isOn)
	return self:provide(repeatKey, isOn ~= false)
end

local buttonKey, ButtonStyle = styled("button", function(parts)
	local label = parts.label:opacity(if parts.disabled or parts.pressed then FADED else 1)
	local sized = if parts.size == "usual" then label else stack({ label }):font(SIZES[parts.size])
	return if parts.corner then stack({ sized }):padding({ leading = 16, trailing = 16, top = 8, bottom = 8 }):border("text"):corner(parts.corner) else sized
end)
controls.ButtonStyle = ButtonStyle

local Button = component(function(props)
	local pressed = reactive.state(false)
	local repeating: any = nil
	local hasRepeated = false
	local function stop()
		if repeating then
			repeating:cancel()
			repeating = nil
		end
	end
	return function()
		local repeats = view.use(repeatKey)
		local parts = {
			label = asView(props.label),
			size = view.use(sizeKey),
			pressed = pressed.value,
			disabled = view.use(view.disabledKey),
			role = props.role or "normal",
			corner = view.use(borderShapeKey),
		}
		return stack({ view.use(buttonKey)(parts) })
			:onTap(function()
				if not hasRepeated then
					props.action()
				end
				hasRepeated = false
			end)
			:onPress(function(on)
				pressed.value = on
				stop()
				if on then
					hasRepeated = false
				end
				if on and repeats then
					repeating = task.start(function()
						task.wait(FIRST_REPEAT)
						while true do
							hasRepeated = true
							task.run(props.action)
							task.wait(NEXT_REPEAT)
						end
					end)
				end
			end)
			:onDisappear(stop)
	end
end)

function controls.Button(label: any, action: () -> (), options: any): any
	if type(action) ~= "function" then
		error("a button needs an action", 2)
	end
	return Button({ label = label, action = action, role = options and options.role })
end

local Link = component(function(props)
	return function()
		local catch = view.use(linkKey)
		return controls.Button(props.label, function()
			if catch(props.address) == false then
				system.openLink(props.address)
			end
		end):describe({ role = "link" })
	end
end)

function controls.Link(label: any, address: string): any
	return Link({ label = label, address = address })
end

local toggleKey, ToggleStyle = styled("toggle", function(parts)
	local box = stack(if parts.on then { icon("check"):font(14) } else {}):width(22):height(22):border("text")
	return row({ parts.label, spacer(), box }):gap(8):opacity(if parts.disabled then FADED else 1)
end)
controls.ToggleStyle = ToggleStyle

local Toggle = component(function(props)
	return function()
		local on = props.on
		return stack({
			view.use(toggleKey)({
				label = labelled(props.label),
				on = on.value,
				disabled = view.use(view.disabledKey),
			}),
		})
			:onTap(function()
				on.value = not on.value
			end)
			:describe({ role = "toggle", label = unseen(props.label), value = if on.value then "on" else "off" })
	end
end)

function controls.Toggle(label: any, on: any): any
	return Toggle({ label = label, on = on })
end

local Spinner = component(function()
	local turn = reactive.state(0)
	return function()
		return icon("refresh"):rotation(turn.value):onAppear(function()
			motion.animate({ curve = "linear", duration = 1, repeats = math.huge }, function()
				turn.value = 360
			end)
		end)
	end
end)

local progressKey, ProgressStyle = styled("progress", function(parts)
	if not parts.fraction then
		return Spinner({})
	end
	return row({
		stack({}):grow(parts.fraction):height(4):background("text"),
		stack({}):grow(1 - parts.fraction):height(4):background("separator"),
	})
end)
controls.ProgressStyle = ProgressStyle

local Progress = component(function(props)
	return function()
		local fraction = props.fraction
		return view.use(progressKey)({ fraction = fraction and math.clamp(fraction, 0, 1) })
	end
end)

function controls.Progress(fraction: number?): any
	return Progress({ fraction = fraction or false })
end

local sliderKey, SliderStyle = styled("slider", function(parts)
	return row({
		stack({}):grow(parts.fraction):height(2):background("text"),
		stack({}):width(16):height(16):background("text"),
		stack({}):grow(1 - parts.fraction):height(2):background("separator"),
	})
		:height(32)
		:opacity(if parts.disabled then FADED else 1)
end)
controls.SliderStyle = SliderStyle

local function limits(options: any): (number, number, number?)
	local low = options and options.min or 0
	local high = options and options.max or 1
	if high <= low then
		error("max must be larger than min", 3)
	end
	return low, high, options and options.step
end

local Slider = component(function(props)
	local dragging = reactive.state(false)
	return function()
		local low: number, high: number, step: number? = props.low, props.high, props.step
		local value: reactive.State<number> = props.value
		local reading = value.value
		local isMirrored = view.use(view.directionKey) == "rightToLeft"
		local parts = {
			value = reading,
			fraction = math.clamp((reading - low) / (high - low), 0, 1),
			dragging = dragging.value,
			disabled = view.use(view.disabledKey),
		}
		return stack({ view.use(sliderKey)(parts) }):onDrag(function(drag: Drag, ended: boolean)
			local along = math.clamp(drag.at.x / drag.size.width, 0, 1)
			local chosen = low + (if isMirrored then 1 - along else along) * (high - low)
			if step then
				chosen = low + math.round((chosen - low) / step) * step
			end
			value.value = math.clamp(chosen, low, high)
			dragging.value = not ended
		end)
			:onAdjust(function(up)
				local by = step or (high - low) / 10
				value.value = math.clamp(reading + (if up then by else -by), low, high)
			end)
			:describe({ role = "slider", label = props.name, value = `{math.round((reading - low) / (high - low) * 100)}%` })
	end
end)

function controls.Slider(value: any, options: any): any
	local low, high, step = limits(options)
	return Slider({ name = options and options.label or words("Slider"), value = value, low = low, high = high, step = step })
end

local stepperKey, StepperStyle = styled("stepper", function(parts)
	return row({ parts.label, spacer(), parts.less, parts.more }):gap(16)
end)
controls.StepperStyle = StepperStyle

local Stepper = component(function(props)
	return function()
		local value, step = props.value, props.step
		local function change(by: number)
			return function()
				value.value = math.clamp(value.value + by, props.low, props.high)
			end
		end
		return view.use(stepperKey)({
			label = labelled(props.label),
			value = value.value,
			less = controls.Button(icon("remove"), change(-step)):disabled(value.value <= props.low):describe({ label = words("Less"), value = value.value }),
			more = controls.Button(icon("add"), change(step)):disabled(value.value >= props.high):describe({ label = words("More"), value = value.value }),
		})
	end
end)

function controls.Stepper(label: any, value: any, options: any): any
	local given = options or {}
	local low, high, step = limits({ min = given.min or -math.huge, max = given.max or math.huge, step = given.step })
	return Stepper({ label = label, value = value, low = low, high = high, step = step or 1 })
end

local fieldKey, TextFieldStyle = styled("text field", function(parts)
	return parts.field
end)
controls.TextFieldStyle = TextFieldStyle

local TextField = component(function(props)
	local focused = reactive.state(false)
	return function()
		local value = props.value
		local field = new("Field")
		field.text = value.value
		field.placeholder = props.placeholder
		field.secure = props.secure
		field.multiline = props.multiline
		field.board = view.use(controls.keyboardKey)
		field.submitLabel = view.use(controls.submitLabelKey)
		field.capitals = view.use(controls.capitalsKey)
		field.plain = view.use(controls.plainKey)
		field
			:onText(function(words)
				value.value = words
			end)
			:onSubmit(view.use(controls.submitKey))
		local focusing = props.focusing
		local mine = if focusing and focusing.value ~= nil then focusing.value else true
		if focusing then
			field.look.focused = focusing.state.value == mine
		end
		field.look.onFocus = function(on)
			focused.value = on
			if focusing and (on or focusing.state.value == mine) then
				focusing.state.value = if on then mine else false
			end
		end
		return view.use(fieldKey)({
			field = field,
			focused = focused.value,
			empty = value.value == "",
			disabled = view.use(view.disabledKey),
		})
	end
end, { focusing = true })

controls.keyboardKey = view.key("keyboard", "default")
controls.submitLabelKey = view.key("submit label", "return")
controls.capitalsKey = view.key("capitals", "never")
controls.plainKey = view.key("plain", false)
controls.submitKey = view.key("submit", function() end)

function modifiers.keyboard(self, kind)
	return self:provide(controls.keyboardKey, kind)
end

function modifiers.submitLabel(self, name)
	return self:provide(controls.submitLabelKey, name)
end

function modifiers.capitals(self, name)
	return self:provide(controls.capitalsKey, name)
end

function modifiers.autocorrect(self, corrects)
	return self:provide(controls.plainKey, corrects == false)
end

local CONTENTS: { [string]: { board: string?, capitals: string?, plain: boolean? } } = {
	name = { capitals = "words" },
	email = { board = "email" },
	phone = { board = "phone" },
	webAddress = { board = "address" },
	streetAddress = { capitals = "words" },
	username = { plain = true },
	password = { plain = true },
	code = { board = "digits" },
}

function modifiers.contentType(self, kind)
	local content = CONTENTS[kind]
	if not content then
		error(`there is no content type '{kind}'`, 2)
	end
	return self:provide(controls.keyboardKey, content.board or "default")
		:provide(controls.capitalsKey, content.capitals or "never")
		:provide(controls.plainKey, content.plain or false)
end

function modifiers.focused(self, state, value)
	if self.kind ~= "Component" or not self.takes or not self.takes.focusing then
		error("focused belongs on a text field, before other views wrap it", 2)
	end
	self.look.focusing = { state = state, value = value }
	return self
end

function modifiers.onSubmit(self, action)
	if self.kind == "Field" then
		self.look.onSubmit = action
		return self
	end
	return self:provide(controls.submitKey, action)
end

function controls.TextArea(placeholder: string, value: any): any
	return controls.TextField(placeholder, value, { multiline = true }):frame({ maxWidth = math.huge, minHeight = 96, align = "top" })
end

function controls.TextField(placeholder: string, value: any, options: any): any
	local given = options or {}
	return TextField({
		placeholder = placeholder,
		value = value,
		secure = given.secure or false,
		multiline = given.multiline or false,
	})
end

local function divider(): any
	return stack({}):frame(FILL):height(1):background("separator")
end
controls.Divider = divider

function controls.Scroll(axis: string, children: { any }): any
	if axis ~= "vertical" and axis ~= "horizontal" then
		error("a scroll view is 'vertical' or 'horizontal'", 2)
	end
	local made = new("Scroll", children)
	made.axis = axis
	return made:align(if axis == "vertical" then "top" else "leading")
end

function controls.Each(items: { any }, key: (any) -> any, draw: (any) -> any): any
	local rows = {}
	local seen = {}
	for index, item in items do
		local name = key(item)
		if seen[name] then
			error(`two items have the key '{name}'`, 2)
		end
		seen[name] = true
		rows[index] = new("Group", { draw(item) }):id(name)
	end
	return new("Group", rows)
end

local listKey, ListStyle = styled("list", function(parts)
	local content = row({
		if parts.chosen then stack({ parts.content }):frame(FILL):align("leading") else parts.content,
		if parts.chosen then icon("check") else false,
	})
		:gap(8)
		:frame(FILL)
		:align("leading")
		:padding(parts.insets or { top = 12, bottom = 12, leading = 16, trailing = 16 })
	if parts.background then
		content:background(parts.background)
	end
	return column({ if parts.first or not parts.divided then false else divider(), content })
end)
controls.ListStyle = ListStyle

local SwipeButton = ButtonStyle(function(parts)
	return parts.label:opacity(if parts.pressed then FADED else 1)
end)

local SwipeRow: any
local FIRST_ROWS = 30
local USUAL_HEIGHT = 48

local function newWindow(): any
	return { heights = {}, total = 0, count = 0, names = {}, first = 1, last = FIRST_ROWS, moved = reactive.state(0) }
end

local function heightOf(window: any, name: any): number
	return window.heights[name] or (if window.count > 0 then window.total / window.count else USUAL_HEIGHT)
end

local function measureRows(window: any, rows: any)
	local heights = window.heights
	for index = window.first, window.last do
		local name, height = window.names[index], rows.sizes[index - window.first + 2]
		if name ~= nil and height then
			local before = heights[name]
			if before then
				window.total -= before
			else
				window.count += 1
			end
			heights[name] = height
			window.total += height
		end
	end
	local start, finish = rows.offset - rows.viewport, rows.offset + rows.viewport * 2
	local first, last = nil, 0
	local top = 0
	for index, name in window.names do
		local bottom = top + heightOf(window, name)
		if bottom >= start and top <= finish then
			first = first or index
			last = index
		end
		top = bottom
	end
	if first and (first ~= window.first or last ~= window.last) then
		window.first, window.last = first, last
		window.moved.value += 1
	end
end

local function isPicked(picked: any, name: any): boolean
	return if type(picked) == "table" then picked[name] == true else picked == name
end

local function pick(picked: any, name: any): any
	if type(picked) ~= "table" then
		return name
	end
	local after = table.clone(picked)
	after[name] = if after[name] then nil else true
	return after
end

function modifiers.selection(self, choice)
	if type(choice) ~= "table" then
		error("selection needs a state", 2)
	end
	self.look.choice = choice
	return self
end

function modifiers.row(self, options)
	self.rowOptions = options
	return self
end

function modifiers.onMove(self, action)
	if type(action) ~= "function" then
		error("onMove needs a function", 2)
	end
	self.look.move = action
	return self
end

local function movable(window: any, lifted: any, index: number, drawn: any, move: any): any
	local now = lifted.value
	local shift = 0
	local isLifted = now and now.from == index
	if isLifted then
		shift = now.by
	elseif now then
		local height = heightOf(window, window.names[now.from])
		if index > now.from and index <= now.to then
			shift = -height
		elseif index < now.from and index >= now.to then
			shift = height
		end
	end
	local function landing(by: number): number
		local to = index
		local left = math.abs(by)
		local step = if by > 0 then 1 else -1
		while window.names[to + step] ~= nil do
			local height = heightOf(window, window.names[to + step])
			if left < height / 2 then
				break
			end
			left -= height
			to += step
		end
		return to
	end
	local content = stack({ drawn }):frame(FILL):offset(0, shift)
	if isLifted then
		content:background("surface")
	elseif now then
		content:animate("snappy", shift)
	end
	return stack({ content })
		:frame(FILL)
		:zIndex(if isLifted then 1 else 0)
		:onDrag(function(drag, ended)
			local to = landing(drag.moved.y)
			if not ended then
				lifted.value = { from = index, by = drag.moved.y, to = to }
				return
			end
			lifted.value = false
			if to ~= index and not drag.cancelled then
				move(index, to)
			end
		end, "held")
end

local function removing(swipe: any): any
	for _, action in swipe and swipe.trailing or {} do
		if action.role == "danger" then
			return action
		end
	end
	return nil
end

local watchKey = view.key("visible rows", false :: any)

function modifiers.onVisibleItems(self, action)
	if type(action) ~= "function" then
		error("onVisibleItems needs a function", 2)
	end
	return self:provide(watchKey, action)
end

local List = component(function(props)
	local lifted = reactive.state(false :: any)
	local window = newWindow()
	local inSight: { [any]: true } = {}
	local function see(action: any, name: any, isVisible: boolean)
		if (inSight[name] or false) == isVisible then
			return
		end
		inSight[name] = if isVisible then true else nil
		local all = {}
		for _, other in window.names do
			if inSight[other] then
				table.insert(all, other)
			end
		end
		action(all)
	end
	local refreshing = reactive.state(false)
	local function refresh()
		if refreshing.value then
			return
		end
		refreshing.value = true
		props.refresh()
		motion.animate("default", function()
			refreshing.value = false
		end)
	end
	return function()
		local _ = window.moved.value
		local editing = view.use(editingKey)
		editing = editing and editing.value
		local draw = view.use(listKey)
		local watch = view.use(watchKey)
		local choice = props.choice
		local items = props.items
		local names: { any } = {}
		local seen: { [any]: true } = {}
		local before, after = 0, 0
		for index, item in items do
			local name = props.key(item)
			if seen[name] then
				error(`two items have the key '{name}'`, 0)
			end
			seen[name] = true
			names[index] = name
			if index < window.first then
				before += heightOf(window, name)
			elseif index > window.last then
				after += heightOf(window, name)
			end
		end
		window.names = names
		local waiting = if refreshing.value then stack({ controls.Progress() }):frame(FILL):height(48) else false
		local rows: { any } = { stack({ waiting }):height(before + (if waiting then 48 else 0)):id("before") }
		for index = window.first, math.min(window.last, #items) do
			local content = props.row(items[index])
			local options = content.rowOptions or {}
			local isChosen = false
			if choice then
				isChosen = isPicked(choice.value, names[index])
			end
			local drawn = draw({
				content = content,
				first = index == 1,
				last = index == #items,
				chosen = isChosen,
				divided = options.divided ~= false,
				insets = options.insets,
				background = options.background,
			})
			if choice and options.selectable ~= false then
				local name = names[index]
				drawn = stack({ drawn })
					:frame(FILL)
					:onTap(function()
						choice.value = pick(choice.value, name)
					end)
					:describe({ chosen = isChosen })
			end
			local removal = editing and removing(content.swipe)
			if removal then
				drawn = row({
					controls.Button(icon("remove"), removal.run):describe({ label = words("Remove") }):padding({ leading = 16 }),
					stack({ drawn }):grow(),
				})
			elseif content.swipe then
				drawn = SwipeRow({ content = drawn, actions = content.swipe })
			end
			if props.move then
				drawn = movable(window, lifted, index, drawn, props.move)
			end
			rows[#rows + 1] = stack({ drawn }):frame(FILL):zIndex(if lifted.value and lifted.value.from == index then 1 else 0):id(names[index])
			if watch then
				local name = names[index]
				rows[#rows]
					:onVisible(function(isVisible)
						see(watch, name, isVisible)
					end)
					:onDisappear(function()
						see(watch, name, false)
					end)
			end
		end
		rows[#rows + 1] = stack({}):height(after):id("after")
		local scroll = controls.Scroll("vertical", rows)
		scroll.look.onRows = function(report)
			measureRows(window, report)
		end
		if props.refresh then
			scroll.look.onRefresh = refresh
		end
		scroll.look.onScroll = props.onScroll
		scroll.look.onScrollPhase = props.onScrollPhase
		scroll.look.scroll = props.scroll
		local jump = props.scroller
		if jump then
			if jump.id ~= nil then
				local offset = 0
				for _, name in names do
					if name == jump.id then
						break
					end
					offset += heightOf(window, name)
				end
				jump = { number = jump.number, glides = jump.glides, offset = offset }
			end
			scroll.look.scroller = jump
		end
		return scroll
	end
end, { refresh = true, scroller = true, onScroll = true, onScrollPhase = true, scroll = true, choice = true, move = true })

function modifiers.refreshable(self, action)
	if type(action) ~= "function" then
		error("refreshable needs a function", 2)
	end
	self.look.refresh = action
	return self
end

local SWIPE_WIDTH = 80
local SWIPE_FULL = 0.6

local swipeKey, SwipeActionStyle = styled("swipe action", function(parts)
	return column({ parts.icon, parts.label:lineLimit(1) })
		:gap(4)
		:frame(WHOLE)
		:background("separator")
end)
controls.SwipeActionStyle = SwipeActionStyle

local opened = reactive.state(false :: any)

SwipeRow = component(function(props)
	local shift = reactive.state(0)
	local me = {}
	local from = 0
	local function settle(to: number)
		motion.animate("snappy", function()
			shift.value = to
			if to ~= 0 then
				opened.value = me
			elseif opened.value == me then
				opened.value = false
			end
		end)
	end
	local function buttons(actions: { any }, side: string): any
		local draw = view.use(swipeKey)
		local made = {}
		for index, action in actions do
			made[index] = controls.Button(
				draw({
					label = text(action.label),
					icon = action.icon and icon(action.icon) or false,
					role = action.role or "normal",
				}),
				function()
					settle(0)
					action.run()
				end
			)
				:style(SwipeButton)
				:width(SWIPE_WIDTH)
				:frame({ maxHeight = math.huge })
		end
		return row(made):frame(WHOLE):align(side)
	end
	return function()
		local leading, trailing = props.actions.leading or {}, props.actions.trailing or {}
		local here = shift.value
		local most, least = #leading * SWIPE_WIDTH, -#trailing * SWIPE_WIDTH
		local function onDrag(drag: any, ended: boolean)
			if drag.moved.x == 0 and not ended then
				from = shift.value
			end
			local wanted = math.clamp(
				from + drag.moved.x,
				if least < 0 then -drag.size.width else 0,
				if most > 0 then drag.size.width else 0
			)
			if not ended then
				shift.value = wanted
				return
			end
			local first = if wanted > 0 then leading[1] else trailing[1]
			if first and props.actions.full ~= false and math.abs(wanted) > drag.size.width * SWIPE_FULL then
				settle(0)
				first.run()
				return
			end
			local heading = wanted + drag.speed.x * 0.15
			settle(if heading < least / 2 and wanted < 0 then least elseif heading > most / 2 and wanted > 0 then most else 0)
		end
		local content = stack({ props.content }):frame(FILL):background("background"):offset(here, 0)
		if here ~= 0 and opened.value == me then
			content:overlay(stack({}):frame(WHOLE):onTap(function()
				settle(0)
			end))
		end
		local made = stack({ content }):frame(FILL)
		if here ~= 0 then
			made:background(if here < 0 then buttons(trailing, "trailing") else buttons(leading, "leading"))
		end
		return made
			:onDrag(onDrag, "horizontal")
			:onChange(opened.value, function(now)
				if now and now ~= me and shift.value ~= 0 then
					settle(0)
				end
			end)
	end
end)

function modifiers.swipeActions(self, actions)
	if type(actions) ~= "table" or not (actions.leading or actions.trailing) then
		error("swipeActions needs leading or trailing actions", 2)
	end
	self.swipe = actions
	return self
end

function controls.List(items: { any }, key: (any) -> any, draw: (any) -> any): any
	return List({ items = items, key = key, row = draw })
end

local sectionKey, SectionStyle = styled("section", function(parts)
	local title = parts.title and parts.title:font(if parts.prominent then "heading" else "footnote")
	if title and parts.toggle then
		title = row({ title, spacer(), icon("forward"):rotation(if parts.open then 90 else 0) })
			:frame(FILL)
			:onTap(parts.toggle)
			:describe({ role = "button", value = if parts.open then "open" else "closed" })
	end
	return column({
		title,
		if parts.open then column(parts.children):frame(FILL):align("leading"):gap(parts.spacing) else false,
		parts.footer and parts.footer:font("footnote"),
	})
		:align("leading")
		:gap(8)
end)
controls.SectionStyle = SectionStyle

local Section = component(function(props)
	return function()
		local options = props.options
		local open = options.open
		local children = {}
		for index, child in props.children do
			if options.divided and index > 1 and child then
				children[#children + 1] = divider()
			end
			children[#children + 1] = child
		end
		local made = view.use(sectionKey)({
			open = not open or open.value,
			toggle = open and function()
				motion.animate("snappy", function()
					open.value = not open.value
				end)
			end,
			prominent = options.prominent or false,
			spacing = options.spacing or 12,
			title = options.title and text(options.title),
			footer = options.footer and text(options.footer),
			children = children,
		})
		return if options.margins then stack({ made }):padding(options.margins) else made
	end
end)

function controls.Section(options: any, children: { any }): any
	return Section({ options = options, children = children })
end

function controls.Form(children: { any }): any
	return controls.Scroll("vertical", { column(children):frame(FILL):align("leading"):gap(24):padding(16) })
end

local searchKey, SearchStyle = styled("search", function(parts)
	local lines: { any } = {
		row({
			icon("search"),
			parts.field,
			if parts.empty then false else controls.Button(icon("close"), parts.clear):describe({ label = words("Clear") }),
		}):gap(8),
	}
	if parts.scopes then
		local scopes = {}
		for index, scope in parts.scopes do
			scopes[index] = text(scope.label)
				:frame(FILL)
				:opacity(if scope.chosen then 1 else FADED)
				:onTap(scope.choose)
				:describe({ role = "tab", chosen = scope.chosen })
		end
		lines[2] = row(scopes):gap(8)
	end
	for index, suggestion in parts.suggestions do
		lines[index + 2] = text(suggestion.label):frame(FILL):align("leading"):height(36):onTap(suggestion.choose):id(index)
	end
	return column(lines):gap(8):padding({ leading = 16, trailing = 16, top = 8, bottom = 8 })
end)
controls.SearchStyle = SearchStyle

local Search = component(function(props)
	local typing = reactive.state(false)
	return function()
		local words, options = props.words, props.options :: any
		local scopes: { any }?, suggestions: { any } = nil, {}
		if options.scopes then
			local made: { any } = {}
			scopes = made
			for index, scope in options.scopes do
				made[index] = {
					label = scope.label,
					chosen = options.scope.value == scope.value,
					choose = function()
						options.scope.value = scope.value
					end,
				}
			end
		end
		local active = options.active or typing
		if active.value and options.suggestions then
			local suggest: (string) -> { string } = options.suggestions
			for index, label in suggest(words.value) do
				suggestions[index] = {
					label = label,
					choose = function()
						words.value = label
						active.value = false
					end,
				}
			end
		end
		return view.use(searchKey)({
			field = controls.TextField(options.prompt or "Search", words)
				:focused(active)
				:submitLabel("search")
				:frame(FILL),
			empty = words.value == "",
			clear = function()
				words.value = ""
			end,
			scopes = scopes,
			suggestions = suggestions,
		})
	end
end)

local screenKey, ScreenStyle = styled("screen", function(parts)
	local title = parts.title:font("heading"):lineLimit(1)
	local back = parts.back and controls.Button(icon("back"), parts.back):describe({ label = words("Back") })
	local side = { maxWidth = math.huge }
	return column({
		row({
			row({ back, row(parts.leading):gap(12) }):grow():align("leading"):gap(12),
			title,
			row(parts.trailing):grow():align("trailing"):gap(12),
		})
			:frame(side)
			:height(48)
			:padding({ leading = 16, trailing = 16 })
			:gap(8),
		parts.search,
		parts.content,
	}):frame({ maxWidth = math.huge, maxHeight = math.huge, align = "top" })
end)
controls.ScreenStyle = ScreenStyle

local Screen = component(function(props)
	return function()
		local leading: { any }, trailing: { any } = {}, {}
		for index, item in props.toolbar or {} do
			local side = if item.place == "leading" then leading else trailing
			side[#side + 1] = new("Group", { item.view }):id(index)
		end
		return view.use(screenKey)({
			title = text(props.title):describe({ role = "heading" }),
			back = view.use(backKey),
			leading = leading,
			trailing = trailing,
			search = props.search and Search(props.search),
			content = column(props.children):frame(FILL):grow():align("top"),
		})
	end
end, { toolbar = true, search = true })

function controls.Screen(title: string, children: { any }): any
	return Screen({ title = title, children = children })
end

function modifiers.toolbar(self, items)
	self.look.toolbar = items
	return self
end

function modifiers.searchable(self, words, options)
	local given: any = if type(options) == "string" then { prompt = options } else options or {}
	if given.scopes and not given.scope then
		error("search scopes need a scope state", 2)
	end
	self.look.search = { words = words, options = given }
	return self
end

local tabsKey, TabsStyle = styled("tabs", function(parts)
	local buttons = {}
	for index, tab in parts.tabs do
		local mark = if tab.badge then text(tab.badge):font("caption"):offset(16, -6) else false
		buttons[index] = column({ stack({ tab.icon, mark }), tab.label:font("caption"):lineLimit(1) })
			:gap(4)
			:frame(FILL)
			:opacity(if tab.chosen then 1 else FADED)
			:onTap(tab.choose)
			:describe({ role = "tab", chosen = tab.chosen })
	end
	return column({
		parts.content,
		parts.accessory,
		divider(),
		row(buttons):frame(FILL):padding({ top = 8, bottom = 8 }),
	}):frame(WHOLE)
end)
controls.TabsStyle = TabsStyle

local Tabs = component(function(props)
	local visited: { [any]: true } = {}
	return function()
		local chosen = props.chosen
		visited[chosen.value] = true
		local pages, tabs = {}, {}
		local last: any = nil
		for index, tab in props.tabs do
			local isChosen = tab.value == chosen.value
			pages[index] = if visited[tab.value] then stack({ tab.view() }):frame(WHOLE):id(tab.value) else false
			if pages[index] and not isChosen then
				pages[index].kind = "Offstage"
			end
			local made = {
				role = tab.role or "normal",
				label = text(tab.label),
				icon = icon(tab.icon),
				badge = tab.badge or false,
				chosen = isChosen,
				choose = function()
					chosen.value = tab.value
				end,
			}
			if tab.hidden then
				continue
			elseif tab.role == "search" then
				last = made
			else
				table.insert(tabs, made)
			end
		end
		if last then
			table.insert(tabs, last)
		end
		return view.use(tabsKey)({ tabs = tabs, accessory = props.accessory, content = stack(pages):frame(WHOLE):grow() })
	end
end)

function controls.Tabs(chosen: any, tabs: { any }, accessory: any?): any
	return Tabs({ chosen = chosen, tabs = tabs, accessory = accessory or false })
end

local pagesKey, PagesStyle = styled("pages", function(parts)
	local dots = {}
	for index = 1, parts.count do
		dots[index] = stack({}):width(8):height(8):corner(4):background("text"):opacity(if index == parts.current then 1 else FADED)
	end
	return column({ parts.content, row(dots):gap(8):height(32):describe({ label = `Page {parts.current} of {parts.count}` }) })
end)
controls.PagesStyle = PagesStyle

local Pages = component(function(props)
	local scroller = controls.scroller()
	local known = props.current.value
	local heading: number? = nil
	return function()
		local current, pages = props.current, props.pages
		local function content(size: any): any
			local shown = {}
			for index, page in pages do
				shown[index] = stack({ page }):width(size.width):height(size.height)
			end
			return controls
				.Scroll("horizontal", shown)
				:frame(WHOLE)
				:snaps("pages")
				:scroller(scroller)
				:onScroll(function(place)
					local page = math.clamp(math.round(place.offset / size.width) + 1, 1, #pages)
					if heading and page ~= heading then
						return
					end
					heading = nil
					if page ~= known then
						known = page
						current.value = page
					end
				end)
				:onAppear(function()
					if known ~= 1 then
						scroller:scrollToOffset((known - 1) * size.width)
					end
				end)
				:onChange(current.value, function(page)
					if page ~= known then
						known, heading = page, page
						motion.animate("default", function()
							scroller:scrollToOffset(((page :: number) - 1) * size.width)
						end)
					end
				end)
		end
		return view.use(pagesKey)({
			content = controls.Measured(content):grow(),
			count = #pages,
			current = current.value,
		})
	end
end)

function controls.Pages(current: any, pages: { any }): any
	return Pages({ current = current, pages = pages })
end

local Navigation = component(function(props)
	return function()
		local path, move = props.path, view.use(pageKey)
		local pages = { stack({ props.root() }):frame(WHOLE):id(0) }
		for depth, route in path.items do
			pages[depth + 1] = stack({ props.screen(route) })
				:frame(WHOLE)
				:background("background")
				:transition(move)
				:id(depth)
				:provide(backKey, function()
					path:remove(#path.items)
				end)
		end
		for depth = 1, #pages - 1 do
			pages[depth].kind = "Offstage"
		end
		return stack(pages):frame(WHOLE)
	end
end)

function controls.Navigation(path: any, root: () -> any, screen: (any) -> any): any
	return Navigation({ path = path, root = root, screen = screen })
end

local presented: { any } = {}

function controls.dismiss()
	for index = #presented, 1, -1 do
		local shown = presented[index]
		if shown.value then
			shown.value = false
			return
		end
	end
end

local DIM = { hex = "#00000066" }

local presentedKey = view.key("presented", false)

function controls.isPresented(): boolean
	return view.use(presentedKey)
end

controls.around = table.freeze(setmetatable({}, {
	__index = function(_, name: string): any
		if name == "enabled" then
			return not view.use(view.disabledKey)
		elseif name == "direction" then
			return view.use(view.directionKey)
		elseif name == "controlSize" then
			return view.use(sizeKey)
		elseif name == "presented" then
			return view.use(presentedKey)
		elseif name == "editing" then
			local editing = view.use(editingKey)
			return if editing then editing.value else false
		end
		error(`a view can't ask for '{name}' around it`, 2)
	end,
}))

local Overlay = component(function(props)
	local function forget()
		local index = table.find(presented, props.shown)
		if index then
			table.remove(presented, index)
		end
	end
	return function()
		local shown = props.shown
		if not shown.value then
			return new("Group", {})
		end
		local function close()
			shown.value = false
		end
		return stack({ props.draw(close, shown) })
			:frame(WHOLE)
			:blocks()
			:onTap(function() end)
			:onAppear(function()
				table.insert(presented, shown)
			end)
			:onDisappear(forget)
			:provide(presentedKey, true)
	end
end)

view.Overlay = Overlay

local sheetKey, SheetStyle = styled("sheet", function(parts)
	local panel = stack({ parts.content })
		:frame(FILL)
		:background("background")
		:padding(16)
		:transition("bottom")
		:blocks()
		:offset(0, parts.pulled)
		:onTap(function() end)
		:onDrag(parts.drag, "vertical")
	if parts.height then
		panel:height(parts.height):align("top")
	end
	return stack({
		stack({}):frame(WHOLE):background(DIM):onTap(parts.close):transition("fade"),
		panel,
	})
		:frame(WHOLE)
		:align("bottom")
end)
controls.SheetStyle = SheetStyle

local alertKey, AlertStyle = styled("alert", function(parts)
	local lines = { parts.title:font("heading"), parts.message }
	for index, action in parts.actions do
		lines[#lines + 1] = new("Group", { action }):id(index)
	end
	return stack({
		stack({}):frame(WHOLE):background(DIM):transition("fade"),
		column(lines):gap(16):padding(24):width(280):background("background"):border("separator"):transition("scale", "snappy"),
	}):frame(WHOLE)
end)
controls.AlertStyle = AlertStyle

local SHEET_SIZES: { [string]: number } = { small = 0.25, medium = 0.5, large = 0.92 }

local function sheetHeight(size: any): number
	local share = if type(size) == "number" then size else SHEET_SIZES[size]
	if not share then
		error(`there is no sheet size '{size}'`, 0)
	end
	return if share <= 1 then share * env.values.height else share
end

local Sheet = component(function(props)
	local pulled = reactive.state(0)
	local place = reactive.state(1)
	return function()
		local options = props.options
		local heights = {}
		for index, size in options.sizes or {} do
			heights[index] = sheetHeight(size)
		end
		table.sort(heights)
		local resting = heights[place.value]
		local shift = pulled.value
		local function drag(moved: any, ended: boolean)
			local by = moved.moved.y
			if not ended then
				local least = if resting then resting - heights[#heights] else 0
				pulled.value = math.max(by, least)
				return
			end
			local heading = by + moved.speed.y * 0.15
			motion.animate("snappy", function()
				pulled.value = 0
				if not resting then
					if heading > moved.size.height * 0.4 and not options.locked then
						props.close()
					end
					return
				end
				local wanted = resting - heading
				if place.value == 1 and wanted < heights[1] * 0.6 and not options.locked then
					props.close()
					return
				end
				for index, height in heights do
					if math.abs(height - wanted) < math.abs(heights[place.value] - wanted) then
						place.value = index
					end
				end
			end)
		end
		return view.use(sheetKey)({
			content = props.content(),
			close = if options.locked then function() end else props.close,
			pulled = math.max(shift, 0),
			height = if resting then resting - math.min(shift, 0) else nil,
			drag = drag,
		})
	end
end)

local Cover = component(function(props)
	return function()
		return stack({ props.content() }):frame(WHOLE):background("background"):transition("bottom")
	end
end)

local Alert = component(function(props)
	return function()
		local options = props.options
		local buttons = {}
		for index, action in options.actions or { { label = words("OK") } } do
			buttons[index] = controls.Button(action.label, function()
				props.close()
				if action.run then
					action.run()
				end
			end, { role = action.role })
		end
		return view.use(alertKey)({
			title = text(options.title),
			message = options.message and text(options.message),
			actions = buttons,
		})
	end
end)

function modifiers.sheet(self, shown, content, options)
	return self:present(Overlay({
		shown = shown,
		draw = function(close)
			return Sheet({ content = content, close = close, options = options or {} })
		end,
	}))
end

function modifiers.cover(self, shown, content)
	return self:present(Overlay({
		shown = shown,
		draw = function()
			return Cover({ content = content })
		end,
	}))
end

function modifiers.alert(self, shown, options)
	return self:present(Overlay({
		shown = shown,
		draw = function(close)
			return Alert({ options = options, close = close })
		end,
	}))
end

local pickerKey, PickerStyle = styled("picker", function(parts)
	local choices = {}
	for index, choice in parts.choices do
		choices[index] = controls.Button(
			row({ text(choice.label), spacer(), if choice.chosen then icon("check") else false }):height(44),
			function()
				choice.choose()
				parts.open.value = false
			end
		):id(index)
	end
	return controls.Button(row({ parts.label, spacer(), text(parts.current), icon("down"):font(13) }):gap(8), function()
		parts.open.value = true
	end):sheet(parts.open, function()
		return column(choices)
	end)
end)
controls.PickerStyle = PickerStyle

local Picker = component(function(props)
	local open = reactive.state(false)
	return function()
		local chosen = props.value
		local current = ""
		local choices = {}
		for index, option in props.options do
			local isChosen = option.value == chosen.value
			if isChosen then
				current = option.label
			end
			choices[index] = {
				label = option.label,
				chosen = isChosen,
				choose = function()
					chosen.value = option.value
				end,
			}
		end
		return view.use(pickerKey)({ label = labelled(props.label), current = current, choices = choices, open = open })
	end
end)

function controls.Picker(label: any, value: any, options: { any }): any
	return Picker({ label = label, value = value, options = options })
end

return controls
