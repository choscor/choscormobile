--!strict
local ui = require("@choscormobile/ui")

local WIDE: ui.Frame = { maxWidth = math.huge }
local WHOLE: ui.Frame = { maxWidth = math.huge, maxHeight = math.huge }
local DIM: ui.Color = { hex = "#00000066" }
local ON_TINT: ui.Color = { light = "#FFFFFF", dark = "#14110E" }
local CARD_CORNER = 16
local EDGE = 16

local AVATARS = { "#B4472F", "#C98A12", "#3F8F6B", "#3A6EA5", "#7A5BA8", "#B5476F", "#5C6670", "#2F7F8C" }

local ROW: ui.Insets = { top = 10, bottom = 10, leading = EDGE, trailing = EDGE }
local LINE: ui.Insets = { top = 8, bottom = 8, leading = EDGE, trailing = EDGE }
local NONE: ui.Insets = { top = 0, bottom = 0, leading = 0, trailing = 0 }

local look = {}

local function all(views: { ui.View }): { ui.Child }
	return views :: any
end

look.onTint = ON_TINT

function look.onBlack(screen: ui.View): ui.View
	return screen:frame(WHOLE):background({ hex = "#000000" }):color("white"):theme("dark"):systemBars("dark")
end

local function colorOf(role: ui.Role): ui.Color
	return if role == "danger" then "danger" else "accent"
end

local function pressing(view: ui.View, pressed: boolean, disabled: boolean): ui.View
	return view:opacity(if disabled then 0.35 elseif pressed then 0.55 else 1)
end

local Plain = ui.ButtonStyle(function(button)
	return pressing(button.label:color(colorOf(button.role)), button.pressed, button.disabled)
end)

look.Filled = ui.ButtonStyle(function(button)
	local label = ui.Stack({ button.label })
		:bold()
		:color(ON_TINT)
		:padding({ leading = 20, trailing = 20 })
		:height(48)
		:frame(WIDE)
		:background(colorOf(button.role))
		:corner(16)
	return pressing(label, button.pressed, button.disabled)
end)

look.Soft = ui.ButtonStyle(function(button)
	local label = ui.Stack({ button.label })
		:color(colorOf(button.role))
		:padding({ leading = 16, trailing = 16 })
		:height(48)
		:frame(WIDE)
		:background("surface")
		:corner(16)
	return pressing(label, button.pressed, button.disabled)
end)

look.Bare = ui.ButtonStyle(function(button)
	return pressing(button.label, button.pressed, button.disabled)
end)

local Switch = ui.ToggleStyle(function(toggle)
	return ui.Row({
		toggle.label,
		ui.Spacer(),
		ui.Stack({ ui.Circle():fill("white"):width(24):height(24) })
			:width(48)
			:height(28)
			:padding(2)
			:align(if toggle.on then "trailing" else "leading")
			:background(if toggle.on then "accent" else "tertiary")
			:corner(14)
			:animate("snappy", toggle.on),
	}):opacity(if toggle.disabled then 0.4 else 1)
end)

local Field = ui.TextFieldStyle(function(parts)
	return ui.Stack({ parts.field }):frame({ maxWidth = math.huge, minHeight = 28, align = "leading" })
end)

local Large = ui.ScreenStyle(function(parts)
	local isRoot = not parts.back and #parts.leading == 0
	local head = if isRoot
		then ui.Row({
			parts.title:font("largeTitle"):bold():lineLimit(1):shrinkText(0.7),
			ui.Spacer(),
			ui.Row(all(parts.trailing)):gap(20),
		})
			:gap(12)
			:height(64)
		else ui.Row({
			ui.Row({
				if parts.back
					then ui.Button(ui.Icon("back"):font(22):padding({ top = 10, bottom = 10, trailing = 12 }), parts.back)
						:describe({ label = if ui.env.locale == "vi" then "Quay lại" else "Back" })
					else false,
				ui.Row(all(parts.leading)):gap(16),
			})
				:grow()
				:align("leading"),
			parts.title:font("heading"):lineLimit(1),
			ui.Row({ ui.Row(all(parts.trailing)):gap(20) }):grow():align("trailing"),
		})
			:gap(8)
			:height(52)
	return ui.Column({
		head:frame(WIDE):padding({ leading = EDGE, trailing = EDGE }),
		parts.search or false,
		parts.content,
	}):frame({ maxWidth = math.huge, maxHeight = math.huge, align = "top" })
end)

local Search = ui.SearchStyle(function(parts)
	local field = ui.Row({
		ui.Icon("search"):font(16):color("secondary"),
		parts.field,
		if parts.empty
			then false
			else ui.Button(ui.Icon("close"):font(14):color("secondary"):padding(6), parts.clear)
				:describe({ label = if ui.env.locale == "vi" then "Xóa" else "Clear" }),
	})
		:gap(8)
		:padding({ leading = 12, trailing = 8 })
		:height(42)
		:background("surface")
		:corner(14)
		:frame(WIDE)
	return ui.Stack({ field }):frame(WIDE):padding({ leading = EDGE, trailing = EDGE, top = 4, bottom = 10 })
end)

local function inset(): ui.View
	return ui.Stack({ ui.Divider() }):frame(WIDE):padding({ leading = EDGE })
end

local function cardCorners(first: boolean, last: boolean): any
	local top, bottom = if first then CARD_CORNER else 0, if last then CARD_CORNER else 0
	return { topLeading = top, topTrailing = top, bottomLeading = bottom, bottomTrailing = bottom }
end

local Rows = ui.ListStyle(function(parts)
	local card = ui.Column({
		if parts.first then false else inset(),
		ui.Stack({ parts.content })
			:frame({ maxWidth = math.huge, minHeight = 52, align = "leading" })
			:padding(parts.insets or NONE),
	})
		:background("surface")
		:corner(cardCorners(parts.first, parts.last))
		:frame(WIDE)
	return ui.Stack({ card }):frame(WIDE):padding({ leading = EDGE, trailing = EDGE })
end)

local function group(insets: ui.Insets)
	return ui.SectionStyle(function(parts)
		local lines: { ui.Child } = {}
		for _, child in parts.children do
			if child then
				if #lines > 0 then
					table.insert(lines, inset())
				end
				table.insert(
					lines,
					ui.Row({ child })
						:frame({ maxWidth = math.huge, minHeight = 52, align = "leading" })
						:padding(insets)
				)
			end
		end
		return ui.Column({
			if parts.title then parts.title:font("footnote"):color("secondary"):padding({ leading = EDGE }) else false,
			ui.Column(lines):frame(WIDE):align("leading"):background("surface"):corner(CARD_CORNER),
			if parts.footer
				then parts.footer:font("footnote"):color("secondary"):padding({ leading = EDGE, trailing = EDGE })
				else false,
		})
			:align("leading")
			:gap(8)
			:frame(WIDE)
	end)
end

local Group = group(LINE)
look.Rows = group(NONE)

function look.row(content: ui.View, insets: ui.Insets?): ui.View
	return ui.Stack({ content })
		:frame({ maxWidth = math.huge, minHeight = 52, align = "leading" })
		:padding(insets or ROW)
end

look.Line = ui.ButtonStyle(function(button)
	local label = look.row(button.label:color(colorOf(button.role)), LINE)
	return pressing(label, button.pressed, button.disabled)
end)

local Bar = ui.TabsStyle(function(parts)
	local tabs: { ui.Child } = {}
	for index, tab in parts.tabs do
		tabs[index] = ui.Column({ tab.icon:font(22), tab.label:font("caption"):lineLimit(1) })
			:gap(3)
			:color(if tab.chosen then "accent" else "secondary")
			:frame({ maxWidth = math.huge, minHeight = 52 })
			:onTap(function(_)
				tab.choose()
			end)
			:describe({ role = "tab", chosen = tab.chosen })
	end
	return ui.Column({ parts.content, parts.accessory, ui.Divider(), ui.Row(tabs):frame(WIDE) }):frame(WHOLE)
end)

local Swiped = ui.SwipeActionStyle(function(parts)
	return ui.Column({ parts.icon and parts.icon:font(20), parts.label:font("caption"):lineLimit(1) })
		:gap(4)
		:color(ON_TINT)
		:frame(WHOLE)
		:background(colorOf(parts.role))
end)

local Value = ui.ValueStyle(function(parts)
	return ui.Row({ parts.label, ui.Spacer(), parts.value:color("secondary") }):gap(12)
end)

local Empty = ui.NoticeStyle(function(parts)
	return ui.Column({
		if parts.icon
			then ui.Stack({ parts.icon:font(34):color("accent") }):width(76):height(76):background("surface"):corner(38)
			else false,
		parts.title:font("heading"),
		if parts.message then parts.message:color("secondary") else false,
		ui.Column(all(parts.actions)):padding({ top = 8 }),
	})
		:gap(10)
		:padding(32)
		:textAlign("center")
		:frame(WHOLE)
end)

local Question = ui.AlertStyle(function(parts)
	local actions: { ui.Child } = {}
	for index, action in parts.actions do
		actions[index] = ui.Group({ action }):id(index)
	end
	return ui.Stack({
		ui.Rectangle():fill(DIM):frame(WHOLE):transition("fade"),
		ui.Column({
			parts.title:font("heading"),
			if parts.message then parts.message:color("secondary") else false,
			ui.Column(actions):gap(8):frame(WIDE):padding({ top = 8 }):style(look.Soft),
		})
			:gap(10)
			:textAlign("center")
			:padding(20)
			:width(300)
			:background("background")
			:corner(24)
			:transition("scale", "snappy"),
	}):frame(WHOLE)
end)

local function grip(): ui.View
	return ui.Capsule():fill("separator"):width(36):height(4):describe({ hidden = true } :: any)
end

local Choosing = ui.ChoicesStyle(function(parts)
	local items: { ui.Child } = {}
	for index, item in parts.items do
		items[index] = ui.Group({ item }):id(index)
	end
	return ui.Stack({
		ui.Rectangle():fill(DIM):frame(WHOLE):onTap(function()
			parts.close()
		end):transition("fade"),
		ui.Column({
			if parts.title then parts.title:font("heading") else false,
			if parts.message then parts.message:color("secondary") else false,
			ui.Column(items):gap(8):frame(WIDE):style(look.Soft),
		})
			:gap(12)
			:textAlign("center")
			:padding({ top = 20, leading = EDGE, trailing = EDGE, bottom = EDGE + ui.env.safeBottom })
			:frame(WIDE)
			:background("background")
			:corner({ topLeading = 24, topTrailing = 24 })
			:onTap(function() end)
			:transition("bottom"),
	})
		:frame(WHOLE)
		:align("bottom")
end)

local Sheet = ui.SheetStyle(function(parts)
	local panel = ui.Column({ grip(), parts.content })
		:gap(12)
		:frame(WIDE)
		:padding({ top = 8, leading = EDGE, trailing = EDGE, bottom = EDGE + ui.env.safeBottom })
		:background("background")
		:corner({ topLeading = 24, topTrailing = 24 })
		:transition("bottom")
		:offset(0, parts.pulled)
		:onTap(function() end)
		:onDrag(parts.drag, "vertical")
	if parts.height then
		panel:height(parts.height):align("top")
	end
	return ui.Stack({ ui.Rectangle():fill(DIM):frame(WHOLE):onTap(function()
			parts.close()
		end):transition("fade"), panel })
		:frame(WHOLE)
		:align("bottom")
end)

local Segments = ui.PickerStyle(function(parts)
	local choices: { ui.Child } = {}
	for index, choice in parts.choices do
		choices[index] = ui.Stack({ ui.Text(choice.label):font("callout"):lineLimit(1):shrinkText(0.7) })
			:color(if choice.chosen then ON_TINT else "text")
			:height(36)
			:frame(WIDE)
			:background(if choice.chosen then "accent" else "clear")
			:corner(10)
			:onTap(function(_)
				choice.choose()
			end)
			:describe({ role = "tab", chosen = choice.chosen })
	end
	return ui.Column({
		parts.label:font("footnote"):color("secondary"),
		ui.Row(choices):gap(4):frame(WIDE),
	})
		:align("leading")
		:gap(6)
		:frame(WIDE)
end)

local WEEKDAYS = {
	en = { "M", "T", "W", "T", "F", "S", "S" },
	vi = { "T2", "T3", "T4", "T5", "T6", "T7", "CN" },
}

function look.weekdays(): { ui.Child }
	local names: { ui.Child } = {}
	for index, name in if ui.env.locale == "vi" then WEEKDAYS.vi else WEEKDAYS.en do
		names[index] = ui.Text(name)
			:font("caption")
			:color("secondary")
			:frame({ maxWidth = math.huge, minHeight = 24 })
			:describe({ hidden = true } :: any)
	end
	return names
end

function look.monthHead(month: ui.Date, before: () -> (), after: () -> ()): ui.View
	local isVietnamese = ui.env.locale == "vi"
	local title = ui.formatDate(month, "MMMM yyyy")
	return ui.Row({
		ui.Text(string.upper(string.sub(title, 1, 1)) .. string.sub(title, 2)):font("heading"):padding({ leading = 8 }),
		ui.Spacer(),
		ui.Button(ui.Icon("back"):font(20):padding(10), before)
			:describe({ label = if isVietnamese then "Tháng trước" else "Earlier month" }),
		ui.Button(ui.Icon("forward"):font(20):padding(10), after)
			:describe({ label = if isVietnamese then "Tháng sau" else "Later month" }),
	}):frame(WIDE)
end

local Dates = ui.DatePickerStyle(function(parts)
	local cells = look.weekdays()
	for _ = 1, parts.skipped do
		table.insert(cells, ui.Stack({}):height(38))
	end
	for _, day in parts.days do
		table.insert(
			cells,
			ui.Stack({
				ui.Stack({ ui.Text(day.day):bold(day.today) })
					:width(36)
					:height(36)
					:color(if day.chosen then ON_TINT elseif day.today then "accent" else "text")
					:background(if day.chosen then "accent" else "clear")
					:corner(18),
			})
				:height(38)
				:frame(WIDE)
				:opacity(if day.disabled then 0.3 else 1)
				:onTap(function(_)
				day.choose()
			end)
				:disabled(day.disabled)
				:describe({ chosen = day.chosen, role = "button" })
		)
	end
	return ui.Column({
		look.monthHead(parts.month, parts.before, parts.after),
		ui.Grid(7, cells),
		if parts.time then ui.Row({ parts.time.hour, parts.time.minute }):gap(24):frame(WIDE) else false,
	}):gap(8)
end)

local STYLES: { ui.Style } = {
	Plain,
	Switch,
	Field,
	Large,
	Search,
	Rows,
	Group,
	Bar,
	Swiped,
	Value,
	Empty,
	Question,
	Choosing,
	Sheet,
	Segments,
	Dates,
}

function look.app(view: ui.View, tint: ui.Color): ui.View
	local styled = ui.Stack({ view }):frame(WHOLE):background("background")
	for _, style in STYLES do
		styled:style(style)
	end
	return styled:tint(tint)
end

function look.avatar(name: string, size: number): ui.View
	local sum = 0
	for _, code in utf8.codes(name) do
		sum = (sum * 31 + code) % 65521
	end
	local initials = ""
	for word in string.gmatch(name, "%S+") do
		local first = string.match(word, "^" .. utf8.charpattern) or ""
		initials = if initials == "" then first else (string.match(initials, "^" .. utf8.charpattern) or "") .. first
	end
	local isName = string.match(name, "^[%d%s%+%-%(%)]*$") == nil
	return ui.Stack({
		if isName
			then ui.Text(initials):font(size * 0.38):bold():textCase("upper")
			else ui.Icon("person"):font(size * 0.55),
	})
		:color("white")
		:width(size)
		:height(size)
		:background({ hex = AVATARS[sum % #AVATARS + 1] })
		:corner(size / 2)
		:describe({ hidden = true } :: any)
end

return table.freeze(look)
