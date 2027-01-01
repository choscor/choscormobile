--!strict
local ui = require("@choscormobile/ui")

type Mail = { id: number, from: string, subject: string }

local function mailKey(mail: Mail) return mail.id end

return function()
	local tab = ui.state("inbox")
	local words = ui.state("")
	local unread = ui.state(0)
	local asking = ui.state(false)
	local zoom = ui.state(1)
	local mails = ui.list<<Mail>>({
		{ id = 1, from = "Lan", subject = "Lunch on Friday?" },
		{ id = 2, from = "Minh", subject = "Photos from the trip" },
		{ id = 3, from = "Library", subject = "Your book is ready" },
	})

	local found = ui.computed(function()
		local matching = {}
		for _, mail in mails.items do
			if string.find(string.lower(mail.from .. mail.subject), string.lower(words.value), 1, true) then
				table.insert(matching, mail)
			end
		end
		return matching
	end)

	local function remove(mail: Mail)
		for index, other in mails.items do
			if other == mail then
				mails:remove(index)
				return
			end
		end
	end

	local function mailRow(mail: Mail)
		return ui.Column {
			ui.Text(mail.from):font("heading"),
			ui.Text(mail.subject):color("secondary"),
		}
			:align("leading")
			:gap(4)
			:onLongPress(function() asking.value = true end)
			:swipeActions {
				leading = { { label = "Unread", icon = "star", run = function() unread.value += 1 end } },
				trailing = { { label = "Delete", icon = "delete", role = "danger", run = function() remove(mail) end } },
			}
	end

	local function inbox()
		return ui.Screen("Inbox", { ui.List(found.value, mailKey, mailRow) })
			:searchable(words, "Search mail")
			:alert(asking, { title = "You held a message" })
	end

	local function picture()
		return ui.Screen("Picture", {
			ui.Icon("picture"):font(120):scale(zoom.value):frame({ maxWidth = math.huge, maxHeight = math.huge })
				:onPinch(function(pinch, ended)
					if ended then
						ui.animate("bouncy", function() zoom.value = 1 end)
					else
						zoom.value = pinch.scale
					end
				end)
				:onTap(function()
					ui.animate("snappy", function() zoom.value = if zoom.value == 1 then 2 else 1 end)
				end, 2),
		})
	end

	return function()
		return ui.Tabs(tab, {
			{ value = "inbox", label = "Inbox", icon = "message", badge = if unread.value > 0 then unread.value else nil, view = inbox },
			{ value = "picture", label = "Picture", icon = "picture", view = picture },
		})
	end
end
