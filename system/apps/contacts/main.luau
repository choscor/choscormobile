--!strict
local form = require("./form")
local list = require("./list")
local look = require("./shared/look")
local numbers = require("./shared/numbers")
local people = require("./people")
local picking = require("./picking")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

type Person = people.Person

local TINT: ui.Color = { light = "#2E7D5B", dark = "#7BD3AC" }

return function()
	if ui.phone.isPicking() then
		local choose = picking(function(name, number)
			ui.phone.finishPicking({ name = name, phone = number })
		end, function() ui.phone.finishPicking() end)
		return function()
			return look.app(choose(), TINT)
		end
	end
	local path = ui.list({} :: { number })
	local words = ui.state("")
	local editing = ui.state(false)
	local deleting = ui.state(false)
	local draft: ui.State<Person> = ui.state(people.empty)
	local editedKey: number? = nil

	local function edit(key: number?)
		editedKey = key
		if key then
			draft.value = people.get(key)
		else
			draft.value = table.freeze({
				name = "",
				numbers = table.freeze({ table.freeze({ kind = "mobile" :: people.Kind, number = "" }) }),
				email = "",
				company = "",
				note = "",
				favorite = false,
			}) :: any
		end
		editing.value = true
	end

	local editor = form.open(
		function()
			return if editedKey then say({ en = "Edit", vi = "Sửa" }) else say({ en = "New contact", vi = "Liên hệ mới" })
		end,
		draft,
		function()
			editing.value = false
		end,
		function()
			local known = editedKey
			local key = people.save(known, draft.value)
			editing.value = false
			if not known then
				path:set({ key })
			end
		end
	)

	local function home(): ui.View
		return ui.Screen(say({ en = "Contacts", vi = "Danh bạ" }), {
			list(words.value, function(entry)
				path:add(entry.key)
			end),
		})
			:searchable(words, say({ en = "Name or number", vi = "Tên hoặc số" }))
			:toolbar({
				{
					view = ui.Button(ui.Icon("add"):font(26):padding(8), function()
						edit(nil)
					end):describe({ label = say({ en = "New contact", vi = "Liên hệ mới" }) }),
				},
			})
	end

	local function fact(name: string, value: string): ui.View
		return ui.Column({
			ui.Text(name):font("footnote"):color("secondary"),
			ui.Text(value):selectable(),
		})
			:align("leading")
			:gap(2)
	end

	local function details(key: number): ui.View
		local person = people.get(key)
		local name = people.shownName(person)
		local phones: { ui.Child } = {}
		for index, entry in person.numbers do
			phones[index] = fact(form.kindName(entry.kind), numbers.show(entry.number)):id(index)
		end
		local more: { ui.Child } = {}
		if person.email ~= "" then
			table.insert(more, fact("Email", person.email))
		end
		if person.note ~= "" then
			table.insert(more, fact(say({ en = "Note", vi = "Ghi chú" }), person.note))
		end
		return ui.Screen("", {
			ui.Form({
				ui.Column({
					look.avatar(name, 96),
					ui.Text(name):font("title"):bold():textAlign("center"),
					if person.company ~= "" and person.company ~= name
						then ui.Text(person.company):color("secondary"):textAlign("center")
						else false,
				})
					:gap(8)
					:frame({ maxWidth = math.huge }),
				if #phones > 0 then ui.Section({}, phones) else false,
				if #more > 0 then ui.Section({}, more) else false,
				ui.Section({}, {
					ui.Button(
						if person.favorite
							then say({ en = "Remove from favorites", vi = "Bỏ khỏi mục yêu thích" })
							else say({ en = "Add to favorites", vi = "Thêm vào mục yêu thích" }),
						function()
							local changed: any = table.clone(person)
							changed.favorite = not person.favorite
							people.save(key, changed)
						end
					):style(look.Line),
					ui.Button(say({ en = "Delete contact", vi = "Xóa liên hệ" }), function()
						deleting.value = true
					end, { role = "danger" }):style(look.Line),
				}):style(look.Rows),
			}),
		})
			:toolbar({
				{
					view = ui.Button(say({ en = "Edit", vi = "Sửa" }), function()
						edit(key)
					end),
				},
			})
			:choices(deleting, {
				title = say({ en = `Delete {name}?`, vi = `Xóa {name}?` }),
				actions = {
					{
						label = say({ en = "Delete", vi = "Xóa" }),
						role = "danger",
						run = function()
							path:set({})
							people.remove(key)
						end,
					},
				},
			})
	end

	return function()
		return look.app(ui.Navigation(path, home, details):cover(editing, editor), TINT)
	end
end
