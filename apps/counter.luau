--!strict
local ui = require("@choscormobile/ui")

return function()
	local count = ui.saved("count", 0)

	return function()
		return ui.Column {
			ui.Text(`Tapped {count.value} times`):font("title"),
			ui.Button("Tap me", function() count.value += 1 end),
			count.value >= 10 and ui.Text("You like tapping."),
		}
			:gap(16)
			:padding(24)
	end
end
