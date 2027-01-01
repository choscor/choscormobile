--!strict
local look = require("./shared/look")
local measure = require("./sms")
local numbers = require("./shared/numbers")
local say = require("./shared/words")
local talks = require("./talks")
local ui = require("@choscormobile/ui")

local TINT: ui.Color = { light = "#3A6EA5", dark = "#8DBBEA" }
local LONGEST_PARTS = 10
local BUBBLE = 0.76
local STATES = {
	kept = { en = "Not sent", vi = "Chưa gửi" },
	waiting = { en = "Sending", vi = "Đang gửi" },
	sent = { en = "Sent", vi = "Đã gửi" },
	delivered = { en = "Delivered", vi = "Đã nhận" },
	failed = { en = "Not sent", vi = "Chưa gửi" },
	unsure = { en = "Maybe not sent", vi = "Có thể chưa gửi" },
}

local function when(date: ui.Date): string
	local now = ui.now()
	if date.year == now.year and date.month == now.month and date.day == now.day then
		return ui.formatDate(date, "HH:mm")
	end
	return ui.formatDate(date, if date.year == now.year then "d MMM" else "d/M/yyyy")
end

return function()
	local path = ui.list({} :: { number })
	local starting = ui.state(false)
	local number = ui.state("")
	local deleting = ui.state(false)
	local removed: number? = nil

	local function isOpen(key: number): boolean
		return path.items[#path.items] == key
	end

	local function listen()
		repeat
			local text = ui.texts.next()
			while text do
				talks.receive(text, isOpen)
				if not ui.texts.keep(text.key) then
					break
				end
				text = ui.texts.next()
			end
			talks.refresh()
		until not ui.texts.change()
	end

	local function open(written: string, name: string)
		starting.value = false
		path:set({ talks.with(written, name) })
	end

	local function askToRemove(key: number)
		removed = key
		deleting.value = true
	end

	local function row(entry: talks.Entry): ui.View
		local talk = entry.talk
		local last = talk.messages[#talk.messages]
		local draft = string.gsub(talk.draft, "%s+", " ")
		local preview = if string.match(draft, "%S")
			then say({ en = `Draft: {draft}`, vi = `Nháp: {draft}` })
			elseif last then (string.gsub(last.text, "%s+", " "))
			else ""
		return look.row(ui.Row({
			look.avatar(talks.shownName(talk), 44),
			ui.Column({
				ui.Row({
					ui.Text(talks.shownName(talk)):font("heading"):lineLimit(1),
					ui.Spacer(),
					if talk.isNew
						then ui.Stack({})
							:width(9)
							:height(9)
							:background("accent")
							:corner(5)
							:describe({ label = say({ en = "New", vi = "Mới" }) })
						else false,
					if last then ui.Text(when(last.at)):font("footnote"):color("secondary") else false,
				}):gap(8),
				ui.Text(preview):font("callout"):color("secondary"):lineLimit(1),
			})
				:align("leading")
				:gap(2)
				:frame({ maxWidth = math.huge, align = "leading" }),
		})
			:gap(12)
			:frame({ maxWidth = math.huge, align = "leading" }))
			:onTap(function()
				path:add(entry.key)
			end)
			:describe({ role = "button" })
			:swipeActions({
				trailing = {
					{
						label = say({ en = "Delete", vi = "Xóa" }),
						icon = "delete",
						role = "danger",
						run = function()
							askToRemove(entry.key)
						end,
					},
				},
				full = false,
			})
	end

	local function home(): ui.View
		local found = talks.latest()
		return ui.Screen(say({ en = "Messages", vi = "Tin nhắn" }), {
			if #found == 0
				then ui.Notice(say({ en = "No messages yet", vi = "Chưa có tin nhắn" }), {
					icon = "message",
					message = say({
						en = "Messages that you send and receive are kept here, on this phone.",
						vi = "Tin nhắn bạn gửi và nhận được giữ ở đây, trên điện thoại này.",
					}),
				})
				else ui.List(found, function(entry)
					return entry.key
				end, row),
		}):toolbar({
			{
				view = ui.Button(ui.Icon("add"):font(26):padding(8), function()
					number.value = ""
					starting.value = true
				end):describe({ label = say({ en = "New message", vi = "Tin nhắn mới" }) }),
			},
		})
	end

	local function bubble(key: number, index: number, message: talks.Message): ui.View
		local isMine = message.state ~= "arrived"
		local side: "leading" | "trailing" = if isMine then "trailing" else "leading"
		return ui.Row({
			if isMine then ui.Spacer() else false,
			ui.Column({
				ui.Stack({ ui.Text(message.text) })
					:color(if isMine then look.onTint else "text")
					:padding({ leading = 14, trailing = 14, top = 9, bottom = 9 })
					:background(if isMine then "accent" else "surface")
					:corner({
						topLeading = 18,
						topTrailing = 18,
						bottomLeading = if isMine then 18 else 5,
						bottomTrailing = if isMine then 5 else 18,
					})
					:contextMenu({
						{
							label = say({ en = "Copy", vi = "Sao chép" }),
							icon = "copy",
							run = function()
								ui.copy(message.text)
							end,
						},
						{
							label = say({ en = "Delete", vi = "Xóa" }),
							icon = "delete",
							role = "danger",
							run = function()
								talks.forget(key, index)
							end,
						},
					}),
				ui.Text(if isMine then `{when(message.at)} · {say(STATES[message.state])}` else when(message.at))
					:font("caption")
					:color("secondary"),
			})
				:align(side)
				:gap(3)
				:frame({ maxWidth = ui.env.width * BUBBLE, align = side }),
			if isMine then false else ui.Spacer(),
		}):frame({ maxWidth = math.huge })
	end

	local function composer(key: number): ui.View
		local talk = talks.get(key)
		local draft = ui.part(function(): string
			return talks.get(key).draft
		end, function(text: string)
			if measure(text).parts <= LONGEST_PARTS then
				talks.write(key, text)
			end
		end)
		local size = measure(talk.draft)
		local isBlank = string.match(talk.draft, "%S") == nil
		return ui.Column({
			if isBlank
				then false
				else ui.Text(if size.parts == 1 then `{size.used}/{size.room}` else `{size.used}/{size.room} · {size.parts} SMS`)
					:font("caption")
					:color("secondary")
					:evenDigits(),
			ui.Row({
				ui.Stack({
					ui.TextField(say({ en = "Message", vi = "Tin nhắn" }), draft, { multiline = true }):capitals("sentences"),
				})
					:padding({ leading = 14, trailing = 14, top = 8, bottom = 8 })
					:background("surface")
					:corner(20)
					:frame({ maxWidth = math.huge }),
				ui.Button(
					ui.Stack({ ui.Icon("send"):font(20) }):color(look.onTint):width(42):height(42):background("accent"):corner(21),
					function()
						talks.send(key)
					end
				)
					:disabled(isBlank)
					:style(look.Bare)
					:describe({ label = say({ en = "Send", vi = "Gửi" }) }),
			})
				:gap(8)
				:align("bottom"),
		})
			:align("trailing")
			:gap(4)
			:padding({ leading = 12, trailing = 12, top = 6, bottom = 10 })
	end

	local function talking(key: number): ui.View
		local talk = talks.get(key)
		local bubbles: { ui.Child } = {}
		for index, message in talk.messages do
			bubbles[index] = bubble(key, index, message):id(index)
		end
		return ui.Screen(talks.shownName(talk), {
			ui.Scroll("vertical", {
				ui.Column(bubbles):gap(10):padding({ leading = 12, trailing = 12, top = 8, bottom = 8 }):frame({ maxWidth = math.huge }),
			})
				:scroll({ start = "bottom" })
				:frame({ maxWidth = math.huge, maxHeight = math.huge }),
			if talks.canReply(talk) then composer(key) else false,
		}):toolbar({
			{
				view = ui.Button(ui.Icon("delete"):font(22):padding(8), function()
					askToRemove(key)
				end):describe({ label = say({ en = "Delete conversation", vi = "Xóa cuộc trò chuyện" }) }),
			},
		})
	end

	local function start(): ui.View
		return ui.Screen(say({ en = "New message", vi = "Tin nhắn mới" }), {
			ui.Form({
				ui.Section({}, {
					ui.TextField(say({ en = "Phone number", vi = "Số điện thoại" }), number):contentType("phone"),
					ui.Button(ui.Label(say({ en = "Choose a contact", vi = "Chọn từ danh bạ" }), "people"), function()
						local person = ui.phone.pickContact()
						if person and person.phone and numbers.isComplete(person.phone) then
							open(person.phone, person.name)
						end
					end),
				}),
				ui.Button(say({ en = "Continue", vi = "Tiếp tục" }), function()
					open(number.value, "")
				end)
					:disabled(not numbers.isComplete(number.value))
					:style(look.Filled),
			}),
		}):toolbar({
			{
				place = "leading",
				view = ui.Button(say({ en = "Cancel", vi = "Hủy" }), function()
					starting.value = false
				end),
			},
		})
	end

	return function()
		return look.app(
			ui.Navigation(path, home, talking)
				:task(listen)
				:onChange(#path.items, function(depth)
					if depth == 0 then
						talks.clean()
					else
						talks.read(path.items[depth])
					end
				end)
				:cover(starting, start)
				:choices(deleting, {
					title = say({ en = "Delete this conversation?", vi = "Xóa cuộc trò chuyện này?" }),
					actions = {
						{
							label = say({ en = "Delete", vi = "Xóa" }),
							role = "danger",
							run = function()
								local key = removed
								path:set({})
								if key then
									talks.remove(key)
								end
							end,
						},
					},
				}),
			TINT
		)
	end
end
