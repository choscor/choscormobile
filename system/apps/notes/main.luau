--!strict
local fold = require("./shared/fold")
local look = require("./shared/look")
local say = require("./shared/words")
local slots = require("./shared/slots")
local ui = require("@choscormobile/ui")

type Note = { read text: string, read edited: ui.Date, read pinned: boolean }
type Row = { key: number, note: Note }

local TINT: ui.Color = { light = "#8F6300", dark = "#F2C14E" }
local LONGEST = 50000
local FIRST_DAY = ui.date({ year = 2000, month = 1, day = 1 })
local EMPTY: Note = table.freeze({ text = "", edited = FIRST_DAY, pinned = false })

local function isBlank(text: string): boolean
	return string.match(text, "%S") == nil
end

local function titleAndRest(text: string): (string, string)
	local title, rest = string.match(text, "^%s*([^\n]*)\n?(.*)$")
	return title or "", (string.gsub(rest or "", "%s+", " "))
end

local function day(date: ui.Date): string
	local now = ui.now()
	if date.year == now.year and date.month == now.month and date.day == now.day then
		return ui.formatDate(date, "HH:mm")
	end
	return ui.formatDate(date, if date.year == now.year then "d MMM" else "d/M/yyyy")
end

return function()
	local notes = slots("note", EMPTY)
	local path = ui.list({} :: { number })
	local words = ui.state("")
	local deleting = ui.state(false)
	local writing = ui.state(false)

	local shown = ui.computed(function(): { Row }
		local wanted = fold(words.value)
		local found: { Row } = {}
		for _, key in notes.keys() do
			local note = notes.get(key)
			if wanted == "" or string.find(fold(note.text), wanted, 1, true) then
				table.insert(found, { key = key, note = note })
			end
		end
		table.sort(found, function(left: Row, right: Row): boolean
			if left.note.pinned ~= right.note.pinned then
				return left.note.pinned
			end
			local gap = ui.between(right.note.edited, left.note.edited)
			return if gap == 0 then left.key > right.key else gap > 0
		end)
		return found
	end)

	local function write(key: number, text: string)
		local before = notes.get(key)
		if before.text ~= text then
			local kept = if #text > LONGEST then before.text else text
			notes.set(key, table.freeze({ text = kept, edited = ui.now(), pinned = before.pinned }))
		end
	end

	local function pin(key: number)
		local before = notes.get(key)
		notes.set(key, table.freeze({ text = before.text, edited = before.edited, pinned = not before.pinned }))
	end

	local function add()
		local key = notes.add(table.freeze({ text = "", edited = ui.now(), pinned = false }))
		writing.value = true
		path:add(key)
	end

	local function row(item: Row): ui.View
		local title, rest = titleAndRest(item.note.text)
		return look.row(ui.Column({
			ui.Row({
				if item.note.pinned then ui.Icon("pin"):font(14):color("accent") else false,
				ui.Text(if title == "" then say({ en = "New note", vi = "Ghi chú mới" }) else title)
					:font("heading")
					:lineLimit(1),
				ui.Spacer(),
			}):gap(6),
			ui.Text(if isBlank(rest) then day(item.note.edited) else `{day(item.note.edited)} · {rest}`):font("callout"):color("secondary"):lineLimit(1),
		})
			:align("leading")
			:gap(3)
			:frame({ maxWidth = math.huge, align = "leading" }))
			:onTap(function()
				path:add(item.key)
			end)
			:swipeActions({
				leading = {
					{
						label = if item.note.pinned
							then say({ en = "Unpin", vi = "Bỏ ghim" })
							else say({ en = "Pin", vi = "Ghim" }),
						icon = "pin",
						run = function()
							pin(item.key)
						end,
					},
				},
				trailing = {
					{
						label = say({ en = "Delete", vi = "Xóa" }),
						icon = "delete",
						role = "danger",
						run = function()
							notes.remove(item.key)
						end,
					},
				},
			})
	end

	local function home(): ui.View
		local found = shown.value
		local body: ui.View
		if #notes.keys() == 0 then
			body = ui.Notice(say({ en = "No notes yet", vi = "Chưa có ghi chú" }), {
				icon = "edit",
				message = say({ en = "Tap the plus button to write one.", vi = "Chạm nút dấu cộng để viết." }),
			})
		elseif #found == 0 then
			body = ui.Notice(say({ en = "Nothing found", vi = "Không tìm thấy" }), { icon = "search" })
		else
			body = ui.List(found, function(item)
				return item.key
			end, row)
		end
		return ui.Screen(say({ en = "Notes", vi = "Ghi chú" }), { body })
			:searchable(words, say({ en = "Search notes", vi = "Tìm ghi chú" }))
			:toolbar({
				{
					view = ui.Button(ui.Icon("add"):font(26):padding(8), add)
						:describe({ label = say({ en = "New note", vi = "Ghi chú mới" }) }),
				},
			})
	end

	local function editor(key: number): ui.View
		local text = ui.part(function()
			return notes.get(key).text
		end, function(text: string)
			write(key, text)
		end)
		return ui.Screen("", {
			ui.TextField(say({ en = "Write something", vi = "Viết gì đó" }), text, { multiline = true })
				:focused(writing)
				:capitals("sentences")
				:lineSpacing(4)
				:frame({ maxWidth = math.huge, maxHeight = math.huge, align = "topLeading" })
				:padding({ leading = 20, trailing = 20, top = 8, bottom = 8 }),
		})
			:toolbar({
				{
					view = ui.Button(ui.Icon("share"):font(22):padding(8), function()
						ui.share(text.value)
					end)
						:disabled(isBlank(text.value))
						:describe({ label = say({ en = "Share", vi = "Chia sẻ" }) }),
				},
				{
					view = ui.Button(ui.Icon("delete"):font(22):padding(8), function()
						deleting.value = true
					end):describe({ label = say({ en = "Delete", vi = "Xóa" }) }),
				},
			})
			:choices(deleting, {
				title = say({ en = "Delete this note?", vi = "Xóa ghi chú này?" }),
				actions = {
					{
						label = say({ en = "Delete", vi = "Xóa" }),
						role = "danger",
						run = function()
							path:set({})
							notes.remove(key)
						end,
					},
				},
			})
	end

	local function clean()
		for _, key in table.clone(notes.keys()) do
			if isBlank(notes.get(key).text) then
				notes.remove(key)
			end
		end
	end

	return function()
		return look.app(
			ui.Navigation(path, home, editor):onChange(#path.items, function(depth)
				if depth == 0 then
					writing.value = false
					clean()
				end
			end),
			TINT
		)
	end
end
