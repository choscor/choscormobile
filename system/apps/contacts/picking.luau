--!strict
local form = require("./form")
local list = require("./list")
local numbers = require("./shared/numbers")
local people = require("./people")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

return function(pick: (name: string, number: string) -> (), cancel: () -> ()): () -> ui.View
	local words = ui.state("")
	local choosing = ui.state(false)
	local chosen: ui.State<people.Person> = ui.state(people.empty)

	local function choose(entry: people.Entry)
		local person = entry.person
		if #person.numbers == 1 then
			pick(people.shownName(person), person.numbers[1].number)
		else
			chosen.value = person
			choosing.value = true
		end
	end

	return function()
		local person = chosen.value
		local name = people.shownName(person)
		local actions: { ui.Action } = {}
		for index, entry in person.numbers do
			actions[index] = {
				label = `{form.kindName(entry.kind)}: {numbers.show(entry.number)}`,
				run = function()
					pick(name, entry.number)
				end,
			}
		end
		return ui.Screen(say({ en = "Choose a contact", vi = "Chọn liên hệ" }), { list(words.value, choose) })
			:searchable(words, say({ en = "Name or number", vi = "Tên hoặc số" }))
			:toolbar({
				{ place = "leading", view = ui.Button(say({ en = "Cancel", vi = "Hủy" }), cancel) },
			})
			:choices(choosing, {
				title = name,
				message = if #actions == 0 then say({ en = "No phone number", vi = "Không có số điện thoại" }) else nil,
				actions = actions,
			})
	end
end
