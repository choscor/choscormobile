--!strict
local form = require("./form")
local look = require("./shared/look")
local numbers = require("./shared/numbers")
local people = require("./people")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

type Entry = people.Entry
type Person = people.Person

local TINT: ui.Color = { light = "#2E7D5B", dark = "#7BD3AC" }

return function()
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

	local function row(entry: Entry): ui.View
		local person = entry.person
		local name = people.shownName(person)
		return ui.Row({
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
			:frame({ maxWidth = math.huge, align = "leading" })
			:onTap(function()
				path:add(entry.key)
			end)
			:describe({ role = "button" })
	end

	local function home(): ui.View
		local found = people.find(words.value)
		local body: ui.View
		if people.count() == 0 then
			body = ui.Notice(say({ en = "No contacts yet", vi = "Chưa có liên hệ" }), {
				icon = "people",
				message = say({ en = "Tap the plus button to add someone.", vi = "Chạm nút dấu cộng để thêm." }),
			})
		elseif #found == 0 then
			body = ui.Notice(say({ en = "Nobody found", vi = "Không tìm thấy ai" }), { icon = "search" })
		else
			body = ui.List(found, function(entry)
				return entry.key
			end, row)
		end
		return ui.Screen(say({ en = "Contacts", vi = "Danh bạ" }), { body })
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
					),
					ui.Button(say({ en = "Delete contact", vi = "Xóa liên hệ" }), function()
						deleting.value = true
					end, { role = "danger" }),
				}),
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
