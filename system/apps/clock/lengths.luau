--!strict
local ui = require("@choscormobile/ui")

local lengths = {}

function lengths.show(seconds: number): string
	local whole = math.max(math.floor(seconds), 0)
	local hours, minutes = whole // 3600, whole // 60 % 60
	local rest = string.format("%02d:%02d", minutes, whole % 60)
	return if hours > 0 then `{hours}:{rest}` else rest
end

function lengths.exact(seconds: number): string
	local tenths = math.max(math.floor(seconds * 10), 0)
	return `{lengths.show(tenths // 10)}{if ui.env.locale == "vi" then "," else "."}{tenths % 10}`
end

function lengths.at(moment: number): string
	return ui.formatDate(ui.add(ui.now(), { seconds = math.floor(moment - ui.clock() + 0.5) }), "HH:mm")
end

return table.freeze(lengths)
