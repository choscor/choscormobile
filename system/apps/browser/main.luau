--!strict
local look = require("./shared/look")
local places = require("./places")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

type Place = { read address: string, read title: string }

local TINT: ui.Color = { light = "#2F7F8C", dark = "#6CC3D0" }
local MOST_VISITS = 200
local WHOLE: ui.Frame = { maxWidth = math.huge, maxHeight = math.huge }
local WIDE: ui.Frame = { maxWidth = math.huge }
local REASONS: { [string]: { en: string, vi: string } } = {
	notAllowed = { en = "Browser may not use the internet. Allow it in Settings.", vi = "Trình duyệt chưa được dùng internet. Hãy cho phép trong Cài đặt." },
	noNetwork = { en = "There is no internet connection.", vi = "Không có kết nối internet." },
	noSuchName = { en = "No site has this address.", vi = "Không có trang nào ở địa chỉ này." },
	noAnswer = { en = "The site does not answer.", vi = "Trang web không trả lời." },
	notTrusted = { en = "The connection is not secure, so the page was not opened.", vi = "Kết nối không an toàn nên trang không được mở." },
	notEncrypted = { en = "The site has no secure connection.", vi = "Trang web không có kết nối an toàn." },
	badRequest = { en = "This address is not right.", vi = "Địa chỉ này không đúng." },
	unknownKind = { en = "This kind of file can't be shown.", vi = "Không thể hiển thị loại tệp này." },
	stopped = { en = "The page needed too much memory or broke, and was closed.", vi = "Trang cần quá nhiều bộ nhớ hoặc bị lỗi nên đã đóng." },
	damaged = { en = "The site sent an answer that can't be read.", vi = "Không đọc được câu trả lời của trang web." },
}

return function()
	local cookies = ui.saved("cookies", {} :: { ui.Cookie })
	local visits = ui.saved("visits", {} :: { Place })
	local marks = ui.saved("marks", {} :: { Place })
	local stored = ui.saved("stored", {} :: { ui.Stored })
	local page = ui.webPage({ cookies = cookies, stored = stored })
	local isStarting = ui.state(true)
	local isTyping = ui.state(false)
	local typed = ui.state("")

	local function open(address: string)
		isStarting.value = false
		isTyping.value = false
		page:load(address)
	end

	local function remember()
		local address, title = page.address.value, page.title.value
		if isStarting.value or page.isLoading.value or page.failure.value or address == "" then
			return
		end
		local kept: { Place } = { { address = address, title = if title == "" then places.host(address) else title } }
		for _, place in visits.value do
			if place.address ~= address and #kept < MOST_VISITS then
				table.insert(kept, place)
			end
		end
		visits.value = kept
	end

	local function isMarked(): boolean
		for _, place in marks.value do
			if place.address == page.address.value then
				return true
			end
		end
		return false
	end

	local function mark()
		local address, title = page.address.value, page.title.value
		local kept: { Place } = {}
		for _, place in marks.value do
			if place.address ~= address then
				table.insert(kept, place)
			end
		end
		if #kept == #marks.value then
			table.insert(kept, 1, { address = address, title = if title == "" then places.host(address) else title })
		end
		marks.value = kept
	end

	local function list(title: string, icon: string, found: { Place }): ui.Child
		if #found == 0 then
			return false
		end
		local rows: { ui.Child } = {}
		for index, place in found do
			rows[index] = ui.Button(
				ui.Row({
					ui.Icon(icon):font(18):color("secondary"),
					ui.Column({
						ui.Text(place.title):lineLimit(1),
						ui.Text(places.host(place.address)):font("footnote"):color("secondary"):lineLimit(1),
					})
						:align("leading")
						:gap(2)
						:frame({ maxWidth = math.huge, align = "leading" }),
				}):gap(14),
				function()
					open(place.address)
				end
			)
				:style(look.Line)
				:id(place.address)
		end
		return ui.Section({ title = title }, rows):style(look.Rows)
	end

	local function start(): ui.View
		local recent: { Place } = {}
		for index = 1, math.min(8, #visits.value) do
			recent[index] = visits.value[index]
		end
		local body: ui.View = if #recent + #marks.value == 0
			then ui.Notice(say({ en = "Where to?", vi = "Bạn muốn đi đâu?" }), {
				icon = "globe",
				message = say({ en = "Type an address or what you look for.", vi = "Nhập địa chỉ hoặc điều bạn muốn tìm." }),
			})
			else ui.Scroll("vertical", {
				ui.Column({
					list(say({ en = "Bookmarks", vi = "Dấu trang" }), "star", marks.value),
					list(say({ en = "Recent", vi = "Gần đây" }), "clock", recent),
				})
					:gap(24)
					:padding(16)
					:frame(WIDE),
			})
		return body:frame(WHOLE)
	end

	local function failed(reason: string): ui.View
		return ui.Notice(say({ en = "The page did not open", vi = "Không mở được trang" }), {
			icon = "warning",
			message = say(REASONS[reason] or REASONS.damaged),
			actions = {
				ui.Button(say({ en = "Try again", vi = "Thử lại" }), function()
					page:reload()
				end):style(look.Soft),
			},
		}):frame(WHOLE)
	end

	local function tool(icon: string, label: string, isOn: boolean, run: () -> ()): ui.View
		return ui.Button(ui.Icon(icon):font(22):padding(11), run):style(look.Bare):disabled(not isOn):describe({ label = label })
	end

	local function bar(): ui.View
		if isTyping.value then
			return ui.Row({
				ui.TextField(say({ en = "Address or search", vi = "Địa chỉ hoặc tìm kiếm" }), typed)
					:focused(isTyping)
					:keyboard("address")
					:submitLabel("go")
					:onSubmit(function()
						local address = places.read(typed.value)
						if address then
							open(address)
						end
					end)
					:frame(WIDE)
					:padding({ leading = 14, trailing = 14 })
					:height(44)
					:background("surface")
					:corner(14),
			}):padding(6)
		end
		local hasPage = not isStarting.value
		local address = if hasPage then page.address.value else ""
		return ui.Row({
			tool("back", say({ en = "Back", vi = "Quay lại" }), hasPage, function()
				if page.canGoBack.value then
					page:back()
				else
					isStarting.value = true
				end
			end),
			ui.Button(
				ui.Row({
					if address == ""
						then ui.Text(say({ en = "Address or search", vi = "Địa chỉ hoặc tìm kiếm" })):color("secondary"):lineLimit(1)
						else ui.Text(places.host(address)):lineLimit(1),
				})
					:frame(WIDE)
					:padding({ leading = 14, trailing = 14 })
					:height(44)
					:background("surface")
					:corner(14),
				function()
					typed.value = address
					isTyping.value = true
				end
			)
				:style(look.Bare)
				:describe({ label = say({ en = "Address", vi = "Địa chỉ" }), value = address }),
			if page.isLoading.value
				then tool("close", say({ en = "Stop", vi = "Dừng" }), true, function()
					page:stop()
				end)
				else tool("refresh", say({ en = "Load again", vi = "Tải lại" }), hasPage, function()
					page:reload()
				end),
			ui.Menu(ui.Icon("more"):font(22):padding(11):describe({ label = say({ en = "More", vi = "Thêm" }), role = "button" }), {
				{
					label = say({ en = "Forward", vi = "Tiến tới" }),
					icon = "forward",
					disabled = not (hasPage and page.canGoForward.value),
					run = function()
						page:forward()
					end,
				},
				{
					label = if isMarked()
						then say({ en = "Remove bookmark", vi = "Bỏ dấu trang" })
						else say({ en = "Add bookmark", vi = "Thêm dấu trang" }),
					icon = "star",
					disabled = not hasPage,
					run = mark,
				},
				{
					label = say({ en = "Start page", vi = "Trang đầu" }),
					icon = "home",
					run = function()
						isStarting.value = true
					end,
				},
				{
					label = say({ en = "Forget visits and sign-ins", vi = "Quên lịch sử và đăng nhập" }),
					icon = "delete",
					role = "danger",
					run = function()
						visits.value = {}
						cookies.value = {}
					end,
				},
			}, { indicator = false }),
		})
			:gap(2)
			:padding(6)
	end

	return function()
		local reason = page.failure.value
		local whole = ui.Column({
			if isStarting.value then start() elseif reason then failed(reason :: string) else ui.WebView(page),
			ui.Divider(),
			bar(),
		})
			:frame(WHOLE)
			:onChange(`{page.address.value}\n{page.title.value}\n{page.isLoading.value}`, remember)
		return look.app(whole, TINT)
	end
end
