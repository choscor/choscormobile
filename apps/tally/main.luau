--!strict
local ui = require("@choscormobile/ui")

local BEST = "best.txt"

return function()
	local count = ui.saved("count", 0)
	local best = ui.state(0)

	local function recall()
		best.value = tonumber(ui.files.read(BEST) or "") or 0
	end

	local function add()
		count.value += 1
		if count.value > best.value then
			best.value = count.value
			ui.files.save(BEST, tostring(best.value))
		end
	end

	return function()
		return ui.Column {
			ui.Text(tostring(count.value)):font(64):evenDigits(),
			ui.Button("One more", add),
			ui.Text(`Best: {best.value}`):font("footnote"),
			ui.Button("Start again", function() count.value = 0 end):disabled(count.value == 0),
		}
			:gap(16)
			:frame({ maxWidth = math.huge, maxHeight = math.huge })
			:task(recall)
	end
end
