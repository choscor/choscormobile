--!strict
local ui = require("@choscormobile/ui")

return function()
	local count = ui.saved("count", 0)

	return function()
		return ui.Column {
			ui.Text(tostring(count.value)):font(64):evenDigits(),
			ui.Button("One more", function() count.value += 1 end),
		}
			:gap(16)
			:frame({ maxWidth = math.huge, maxHeight = math.huge })
	end
end
