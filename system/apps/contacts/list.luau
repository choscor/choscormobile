--!strict
local look = require("./shared/look")
local people = require("./people")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

type Entry = people.Entry

return function(words: string, choose: (Entry) -> ()): ui.View
	local function row(entry: Entry): ui.View
		local person = entry.person
		local name = people.shownName(person)
		return look.row(ui.Row({
			look.avatar(name, 40),
			ui.Column({
				ui.Text(name):lineLimit(1),
				if person.company ~= "" and person.company ~= name
					then ui.Text(person.company):font("footnote"):color("secondary"):lineLimit(1)
					else false,
			})
				:align("leading")
				:gap(2),
			ui.Spacer(),
			if person.favorite then ui.Icon("star"):font(16):color("accent") else false,
		})
			:gap(12)
			:frame({ maxWidth = math.huge, align = "leading" }))
			:onTap(function()
				choose(entry)
			end)
			:describe({ role = "button" })
	end

	local found = people.find(words)
	if people.count() == 0 then
		return ui.Notice(say({ en = "No contacts yet", vi = "Chưa có liên hệ" }), {
			icon = "people",
			message = say({ en = "Add someone in Contacts.", vi = "Hãy thêm người trong Danh bạ." }),
		})
	elseif #found == 0 then
		return ui.Notice(say({ en = "Nobody found", vi = "Không tìm thấy ai" }), { icon = "search" })
	end
	return ui.List(found, function(entry)
		return entry.key
	end, row)
end
