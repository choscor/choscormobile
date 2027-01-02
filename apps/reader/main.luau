--!strict
local ui = require("@choscormobile/ui")

local PAGES = { "https://example.com/" }
local LONGEST = 400

return function()
	local found = ui.list({} :: { string })
	local isBusy = ui.state(false)

	local function read()
		isBusy.value = true
		found:set({})
		for _, page in PAGES do
			local answer, reason = ui.fetch(page)
			if answer then
				print("read", answer.status, #answer.body)
				found:add(string.sub(answer.body, 1, LONGEST))
			else
				print("not read", reason)
				found:add(`{page}: {reason}`)
			end
		end
		isBusy.value = false
	end

	return function()
		return ui.Column({
			ui.Button("Read", read):disabled(isBusy.value),
			ui.Each(found.items, function(text)
				return text
			end, function(text)
				return ui.Text(text):font("footnote")
			end),
		})
			:gap(16)
			:padding(20)
			:frame({ maxWidth = math.huge, maxHeight = math.huge, align = "top" })
	end
end
