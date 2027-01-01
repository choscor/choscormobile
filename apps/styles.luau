--!strict
local ui = require("@choscormobile/ui")

local Filled = ui.ButtonStyle(function(button)
	local color: ui.Color = if button.role == "danger" then "danger" else "accent"
	return button.label
		:color("background")
		:bold()
		:padding({ top = 12, bottom = 12, leading = 20, trailing = 20 })
		:background(if button.disabled then "tertiary" else color)
		:corner(12)
		:opacity(if button.pressed then 0.6 else 1)
end)

local Switch = ui.ToggleStyle(function(toggle)
	return ui.Row {
		toggle.label,
		ui.Spacer(),
		ui.Stack { ui.Stack({}):width(26):height(26):background("white"):corner(13) }
			:width(50)
			:height(30)
			:padding(2)
			:align(if toggle.on then "trailing" else "leading")
			:background(if toggle.on then "accent" else "tertiary")
			:corner(15),
	}
end)

local Boxed = ui.TextFieldStyle(function(parts)
	return ui.Stack { parts.field }
		:padding(12)
		:background("surface")
		:corner(10)
		:border(if parts.focused then "accent" else "surface", 2)
end)

local function card(view: ui.View): ui.View
	return ui.Stack({ view }):padding(16):background("surface"):corner(16)
end

return function()
	local name = ui.state("")
	local on = ui.state(true)

	return function()
		return ui.Column {
			ui.Text("One style, every control"):font("title"),
			ui.TextField("Your name", name),
			ui.Toggle("Notifications", on):apply(card),
			ui.Row {
				ui.Button("Save", function() end):disabled(name.value == ""),
				ui.Button("Delete", function() name.value = "" end, { role = "danger" }),
			}
				:gap(12),
		}
			:gap(20)
			:padding(24)
			:align("leading")
			:style(Filled)
			:style(Switch)
			:style(Boxed)
	end
end
