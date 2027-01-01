--!strict
local ui = require("@choscormobile/ui")

export type Said = { read en: string, read vi: string }

local function say(said: Said): string
	return if ui.env.locale == "vi" then said.vi else said.en
end

return say
