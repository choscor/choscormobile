--!strict
local ui = require("@choscormobile/ui")

local lengths = {}

local START = ui.date({ year = 2020, month = 1, day = 1 })

function lengths.clock(): number
	return ui.between(START, ui.now())
end

function lengths.show(seconds: number): string
	local whole = math.max(math.floor(seconds), 0)
	local hours, minutes = whole // 3600, whole // 60 % 60
	local rest = string.format("%02d:%02d", minutes, whole % 60)
	return if hours > 0 then `{hours}:{rest}` else rest
end

return table.freeze(lengths)
