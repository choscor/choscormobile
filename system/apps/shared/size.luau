--!strict
local ui = require("@choscormobile/ui")

local function size(bytes: number): string
	if bytes < 1024 then
		return `{bytes} B`
	elseif bytes < 1024 * 1024 then
		return `{math.ceil(bytes / 1024)} KB`
	end
	local tenths = string.format("%.1f", bytes / 1024 / 1024)
	return `{if ui.env.locale == "vi" then (string.gsub(tenths, "%.", ",")) else tenths} MB`
end

return size
