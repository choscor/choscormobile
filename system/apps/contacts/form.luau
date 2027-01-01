--!strict
local people = require("./people")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

type Person = people.Person
type Number = people.Number

local KINDS: { people.Kind } = { "mobile", "home", "work" }
local MOST_NUMBERS = 8

local form = {}

function form.kindName(kind: people.Kind): string
	if kind == "home" then
		return say({ en = "Home", vi = "Nhà" })
	elseif kind == "work" then
		return say({ en = "Work", vi = "Cơ quan" })
	end
	return say({ en = "Mobile", vi = "Di động" })
end

function form.open(title: () -> string, draft: ui.State<Person>, cancel: () -> (), save: () -> ()): () -> ui.View
	local function change(name: string, value: any)
		local changed: any = table.clone(draft.value)
		changed[name] = value
		draft.value = table.freeze(changed)
	end

	local function field(name: "name" | "email" | "company" | "note"): ui.State<string>
		return ui.part(function(): string
			return (draft.value :: any)[name]
		end, function(value: string)
			change(name, value)
		end)
	end

	local function changeNumbers(work: ({ Number }) -> ())
		local changed = table.clone(draft.value.numbers)
		work(changed)
		change("numbers", table.freeze(changed))
	end

	local function numberRow(index: number, entry: Number): ui.View
		local number = ui.part(function(): string
			local now = draft.value.numbers[index]
			return if now then now.number else ""
		end, function(value: string)
			changeNumbers(function(all)
				all[index] = table.freeze({ kind = all[index].kind, number = value })
			end)
		end)
		local kinds: { ui.Action } = {}
		for place, kind in KINDS do
			kinds[place] = {
				label = form.kindName(kind),
				run = function()
					changeNumbers(function(all)
						all[index] = table.freeze({ kind = kind, number = all[index].number })
					end)
				end,
			}
		end
		return ui.Row({
			ui.Menu(
				ui.Text(form.kindName(entry.kind)):color("accent"):lineLimit(1):shrinkText(0.8):frame({ width = 76, align = "leading" }),
				kinds
			),
			ui.TextField(say({ en = "Number", vi = "Số điện thoại" }), number):contentType("phone"):frame({ maxWidth = math.huge }),
			ui.Button(ui.Icon("remove"):font(20):padding(6), function()
				changeNumbers(function(all)
					table.remove(all, index)
				end)
			end, { role = "danger" }):describe({ label = say({ en = "Remove this number", vi = "Xóa số này" }) }),
		}):gap(8)
	end

	return function()
		local now = draft.value
		local rows: { ui.Child } = {}
		for index, entry in now.numbers do
			rows[index] = numberRow(index, entry):id(index)
		end
		if #rows < MOST_NUMBERS then
			rows[#rows + 1] = ui.Button(ui.Label(say({ en = "Add a number", vi = "Thêm số" }), "add"), function()
				changeNumbers(function(all)
					table.insert(all, table.freeze({ kind = "mobile" :: people.Kind, number = "" }))
				end)
			end):id("add")
		end
		return ui.Screen(title(), {
			ui.Form({
				ui.Section({}, {
					ui.TextField(say({ en = "Name", vi = "Họ và tên" }), field("name")):capitals("words"):contentType("name"),
					ui.TextField(say({ en = "Company", vi = "Công ty" }), field("company")):capitals("words"),
				}),
				ui.Section({ title = say({ en = "Phone", vi = "Điện thoại" }) }, rows),
				ui.Section({ title = say({ en = "More", vi = "Thêm" }) }, {
					ui.TextField("Email", field("email")):contentType("email"),
					ui.TextField(say({ en = "Note", vi = "Ghi chú" }), field("note"), { multiline = true }),
				}),
			}),
		}):toolbar({
			{ place = "leading", view = ui.Button(say({ en = "Cancel", vi = "Hủy" }), cancel) },
			{
				view = ui.Button(ui.Text(say({ en = "Save", vi = "Lưu" })):bold(), save):disabled(people.isEmpty(now)),
			},
		})
	end
end

return table.freeze(form)
