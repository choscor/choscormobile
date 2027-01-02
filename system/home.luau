--!strict
local home = require("@choscormobile/home")
local ui = require("@choscormobile/ui")

local HIDDEN = { hidden = true }
local PAPER: ui.Color = { light = "#FFF3DC", dark = "#1C120B" }
local PAPER_BELOW: ui.Color = { light = "#FFDCA8", dark = "#3A210F" }
local COAT: ui.Color = { light = "#FFD08A", dark = "#4A2A12" }
local INK: ui.Color = { light = "#4A2208", dark = "#FFE3AE" }
local BAR_TEXT = 13

local WORDS = {
	en = {
		stopped = "%s stopped working. You can open it again.",
		silent = "%s did not answer, so it was closed.",
		running = "Running apps",
		close = "Close %s",
		ok = "OK",
		rings = "Time is up",
		silence = "Stop",
		app = "An app",
		ringing = "%s: time is up",
		text = "1 new text",
		texts = "%d new texts",
		lock = "Lock the phone",
		delete = "Delete the last digit",
		new = "Choose a passcode with 6 or more digits",
		again = "Type the same passcode again",
		renew = "Choose a new passcode with 6 or more digits",
		now = "Enter your current passcode to choose a new one",
		keep = "Keep the old passcode",
		widgets = "Widgets",
		apps = "Apps",
		add = "Add",
		done = "Done",
		empty = "Put what your apps show here. Press Add to choose.",
		none = "No app offers a widget yet. Open an app once and look again.",
		hide = "Hide",
		gone = "This app no longer offers this widget",
		small = "Small",
		medium = "Medium",
		large = "Large",
		different = "The passcodes were different. Choose one again.",
		enter = "Enter your passcode",
		checking = "Checking…",
		wrong = "Wrong passcode. Try again.",
		rest = "Too many wrong passcodes. Wait %s before the next try.",
		failed = "The phone can't read its storage.",
		digits = "%d digits entered",
		seconds = "%d seconds",
		minutes = "%d minutes",
		offer = "Install this app? It can only reach its own data. The phone doesn't know who made it.",
		install = "Install",
		newer = "Update this app? It comes from the same maker as the one you have, and keeps what it saved. The phone doesn't know who the maker is.",
		update = "Update",
		old = "You already have this version of the app, or a newer one.",
		unsigned = "This app can't be installed, because nobody signed it.",
		later = "Not now",
		name = "This app can't be installed, because its name isn't allowed.",
		taken = "This app can't be installed, because its name looks like an app that you have.",
		full = "This app can't be installed, because there are too many apps.",
		picking = "%s for %s",
		damaged = "This app can't be installed, because it is damaged.",
		space = "There was not enough space to install this app.",
		remove = "Remove",
		cancel = "Cancel",
		connect = "Let this app use the internet?",
		allow = "Allow",
		refuse = "Don't allow",
		confirm = "Remove this app and everything it saved?",
	},
	vi = {
		stopped = "%s đã dừng đột ngột. Bạn có thể mở lại.",
		silent = "%s không phản hồi nên đã được đóng.",
		running = "Ứng dụng đang mở",
		close = "Đóng %s",
		ok = "OK",
		rings = "Đã đến giờ",
		silence = "Tắt",
		app = "Một ứng dụng",
		ringing = "%s: đã đến giờ",
		text = "1 tin nhắn mới",
		texts = "%d tin nhắn mới",
		lock = "Khóa điện thoại",
		delete = "Xóa số cuối",
		new = "Chọn mật mã có ít nhất 6 chữ số",
		again = "Nhập lại mật mã vừa chọn",
		renew = "Chọn mật mã mới có ít nhất 6 chữ số",
		now = "Nhập mật mã hiện tại để chọn mật mã mới",
		keep = "Giữ mật mã cũ",
		widgets = "Tiện ích",
		apps = "Ứng dụng",
		add = "Thêm",
		done = "Xong",
		empty = "Đặt thông tin từ ứng dụng ở đây. Bấm Thêm để chọn.",
		none = "Chưa ứng dụng nào có tiện ích. Hãy mở một ứng dụng rồi xem lại.",
		hide = "Ẩn",
		gone = "Ứng dụng không còn tiện ích này",
		small = "Nhỏ",
		medium = "Vừa",
		large = "Lớn",
		different = "Hai mật mã khác nhau. Hãy chọn lại.",
		enter = "Nhập mật mã",
		checking = "Đang kiểm tra…",
		wrong = "Sai mật mã. Hãy thử lại.",
		rest = "Sai mật mã quá nhiều lần. Hãy chờ %s rồi thử lại.",
		failed = "Điện thoại không đọc được bộ nhớ.",
		digits = "Đã nhập %d chữ số",
		seconds = "%d giây",
		minutes = "%d phút",
		offer = "Cài ứng dụng này? Ứng dụng chỉ truy cập được dữ liệu của chính nó. Điện thoại không biết ai tạo ra nó.",
		install = "Cài đặt",
		newer = "Cập nhật ứng dụng này? Bản mới đến từ cùng nhà phát triển với bản bạn đang có và giữ lại dữ liệu đã lưu. Điện thoại không biết nhà phát triển là ai.",
		update = "Cập nhật",
		old = "Bạn đã có phiên bản này hoặc phiên bản mới hơn.",
		unsigned = "Không thể cài ứng dụng này vì tệp chưa được ký.",
		later = "Để sau",
		name = "Không thể cài ứng dụng này vì tên không hợp lệ.",
		taken = "Không thể cài ứng dụng này vì tên giống một ứng dụng bạn đã có.",
		full = "Không thể cài ứng dụng này vì đã có quá nhiều ứng dụng.",
		picking = "%s cho %s",
		damaged = "Không thể cài ứng dụng này vì tệp bị hỏng.",
		space = "Không đủ chỗ trống để cài ứng dụng này.",
		remove = "Gỡ",
		cancel = "Hủy",
		connect = "Cho phép ứng dụng này dùng internet?",
		allow = "Cho phép",
		refuse = "Không cho phép",
		confirm = "Gỡ ứng dụng này và mọi dữ liệu của nó?",
	},
}

local function word(name: string): string
	local words: any = if ui.env.locale == "vi" then WORDS.vi else WORDS.en
	return words[name]
end

local function appWith(id: number?): home.Installed?
	for _, app in home.apps() do
		if app.id == id then
			return app
		end
	end
	return nil
end

local function nameOf(app: home.Installed): string
	return if ui.env.locale == "vi" and app.vietnamese ~= "" then app.vietnamese else app.name
end

local function tile(app: home.Installed, size: number): ui.View
	return ui.Stack { ui.Icon(app.icon):font(size * 0.5):color("white") }
		:width(size)
		:height(size)
		:background({ hex = app.color })
		:corner(size * 0.3)
end

local Launcher = ui.ButtonStyle(function(button)
	return button.label:scale(if button.pressed then 0.92 else 1):animate("snappy", button.pressed)
end)

local leaving = ui.state(nil :: home.Installed?)

local function nameHeight(): number
	return math.ceil(16 * math.max(1, ui.env.textSize))
end

local function launcher(app: home.Installed): ui.View
	local button = ui.Button(
		ui.Column {
			tile(app, 60),
			ui.Text(nameOf(app)):font(12):color(INK):lineLimit(1):shrinkText(0.6):frame({ minHeight = nameHeight() }),
		}
			:gap(6)
			:frame({ maxWidth = math.huge }),
		function() home.open(app.id) end
	):describe({ label = nameOf(app) })
	if not app.canRemove then
		return button
	end
	return button:contextMenu({
		{ label = word("remove"), icon = "delete", role = "danger", run = function() leaving.value = app end },
	})
end

local now = ui.state(ui.now())

local function followTime()
	while true do
		now.value = ui.now()
		ui.wait(60 - now.value.second)
	end
end

local function clock(at: ui.Date): string
	return ui.formatDate(at, "HH:mm")
end

local function alarmed(id: number): string
	local app = appWith(id)
	return if app then nameOf(app) else word("app")
end

local function counted(texts: { count: number }): string
	return if texts.count == 1 then word("text") else string.format(word("texts"), texts.count)
end

local BAR_CARD = { width = 200, height = 36, scale = 0.72 }

local function barCard(place: home.Place): ui.View | false
	for _, card in home.live() do
		local app = appWith(card.app)
		if app and card.app ~= place.front and table.find(card.sizes, "compact") then
			return ui.Stack {
				ui.Row { tile(app, 24), home.LiveCard(card, "compact"):grow(1) }
					:gap(4)
					:padding({ leading = 6 })
					:frame({ width = BAR_CARD.width, height = BAR_CARD.height })
					:color("text")
					:background("surface")
					:corner(18)
					:clip()
					:scale(BAR_CARD.scale),
			}
				:frame({ width = BAR_CARD.width * BAR_CARD.scale, height = ui.env.safeTop })
				:describe({ group = nameOf(app) })
		end
	end
	return false
end

local function bar(name: string?, place: home.Place): ui.View
	local rings, texts = place.rings, place.texts
	return ui.Row {
		ui.Text(name or ""):lineLimit(1),
		ui.Spacer(),
		if place.view == "app" and not place.dark then barCard(place) else false,
		ui.Spacer(),
		name and #rings > 0 and ui.Icon("bell")
			:font(16)
			:padding({ trailing = 6 })
			:describe({ label = string.format(word("ringing"), alarmed(rings[1])) }) or false,
		name and texts and ui.Icon("message"):font(16):padding({ trailing = 6 }):describe({ label = counted(texts) })
			or false,
		name and ui.Text(clock(now.value)):evenDigits() or false,
	}
		:font(BAR_TEXT)
		:bold()
		:padding({ leading = 20, trailing = 20 })
		:height(ui.env.safeTop)
end

local function strip(color: string): ui.View
	return ui.Stack { ui.Capsule():fill(color):opacity(0.35):width(96):height(4) }
		:height(ui.env.safeBottom)
		:frame({ maxWidth = math.huge })
		:describe(HIDDEN)
end

local function troubled(place: home.Place): ui.View | false
	local app = appWith(place.stopped or place.silent)
	if not app then
		return false
	end
	local text = string.format(word(if place.stopped then "stopped" else "silent"), nameOf(app))
	return ui.Row {
		tile(app, 36),
		ui.Text(text):font("footnote"):color("text"):frame({ maxWidth = math.huge, align = "leading" }),
		ui.Button(ui.Text(word("ok")):bold():color(INK):padding(8), home.dismiss),
	}
		:gap(12)
		:padding(12)
		:background("background")
		:corner(18)
		:transition("fade")
end

local function ringing(place: home.Place, most: number): ui.View | false
	if #place.rings == 0 then
		return false
	end
	local rows: { ui.Child } = {}
	for number, id in place.rings do
		if number > most then
			break
		end
		local app = appWith(id)
		local name = alarmed(id)
		table.insert(
			rows,
			ui.Row {
				if app then tile(app, 36) else ui.Icon("bell"):font(24),
				ui.Column { ui.Text(name):bold():lineLimit(1), ui.Text(word("rings")):font("footnote") }
					:align("leading")
					:frame({ maxWidth = math.huge, align = "leading" }),
				ui.Button(ui.Text(word("silence")):bold():color(INK):padding(8), function()
					home.silence(id)
				end):describe({ label = `{word("silence")}, {name}` }),
			}
				:gap(12)
				:id(id)
		)
	end
	return ui.Column(rows)
		:gap(8)
		:color("text")
		:padding(12)
		:background("background")
		:corner(18)
		:transition("fade")
end

local function arrived(place: home.Place): ui.View | false
	local texts = place.texts
	local app = texts and appWith(texts.app)
	if not (texts and app) then
		return false
	end
	local shown = ui.Row {
		tile(app, 36),
		ui.Text(counted(texts)):bold():lineLimit(1):frame({ maxWidth = math.huge, align = "leading" }),
	}
		:gap(12)
		:color("text")
		:padding(12)
		:background("background")
		:corner(18)
	if place.view == "lock" then
		return shown:transition("fade")
	end
	return ui.Button(shown, function()
		home.open(app.id)
	end)
		:style(Launcher)
		:describe({ label = counted(texts) })
		:transition("fade")
end

local function liveCard(app: home.Installed, card: home.Live, size: "compact" | "expanded"): ui.View
	local shown = if size == "compact"
		then ui.Row { tile(app, 24), home.LiveCard(card, size):frame({ maxWidth = math.huge, height = 36 }):clip() }
			:gap(4)
			:padding({ top = 6, bottom = 6, leading = 12, trailing = 4 })
		else ui.Column {
			ui.Row { tile(app, 20), ui.Text(nameOf(app)):font("footnote"):bold():lineLimit(1) }
				:gap(6)
				:padding({ top = 10, leading = 14 }),
			home.LiveCard(card, size):frame({ maxWidth = math.huge, maxHeight = 110 }):fixedSize("vertical"):clip(),
		}:align("leading")
	return shown:color("text"):background("background"):corner(18)
end

local function liveCards(most: number, place: home.Place): { ui.Child }
	local isLocked = place.view == "lock"
	local size: "compact" | "expanded" = if isLocked or ui.env.height < 700 then "compact" else "expanded"
	local found: { ui.Child } = {}
	for _, card in home.live() do
		local app = appWith(card.app)
		if app and #found < most and table.find(card.sizes, size) then
			local shown = liveCard(app, card, size)
			if isLocked then
				shown = shown:width(300)
			else
				shown = ui.Button(shown, function() home.open(app.id) end):contextMenu({
					{ label = word("hide"), icon = "close", run = function() home.hideLive(app.id) end },
				})
			end
			table.insert(found, shown:describe({ group = nameOf(app) }):transition("fade"):id(`{card.app} {card.index}`))
		end
	end
	return found
end

local function question(app: home.Installed, text: string, actions: { ui.Child }): ui.View
	return ui.Column {
		ui.Row {
			tile(app, 44),
			ui.Column {
				ui.Text(nameOf(app)):bold():lineLimit(1),
				ui.Text(text):font("footnote"),
			}
				:align("leading")
				:gap(2)
				:frame({ maxWidth = math.huge, align = "leading" }),
		}:gap(12),
		ui.Row(actions):gap(8):frame({ maxWidth = math.huge, align = "trailing" }),
	}
		:gap(8)
		:color("text")
		:padding(12)
		:background("background")
		:corner(18)
		:transition("fade")
end

local function choice(label: string, run: () -> ()): ui.View
	return ui.Button(
		ui.Text(word(label)):bold():color(INK):padding({ top = 8, bottom = 8, leading = 12, trailing = 12 }),
		run
	)
end

local function wanted(): home.Installed?
	for _, app in home.apps() do
		if app.id == home.place().removes and app.canRemove then
			return app
		end
	end
	return nil
end

local function connecting(): home.Installed?
	for _, app in home.apps() do
		if app.id == home.place().connects then
			return app
		end
	end
	return nil
end

local function asked(): ui.View | false
	local connects = connecting()
	if connects then
		local function answer(isAllowed: boolean): () -> ()
			return function()
				home.letConnect(connects.id, isAllowed)
			end
		end
		return question(connects, word("connect"), {
			choice("refuse", answer(false)),
			choice("allow", answer(true)),
		})
	end
	local app, offer = leaving.value or wanted(), home.offer()
	if app then
		local function done()
			leaving.value = nil
			if home.place().removes then
				home.dismiss()
			end
		end
		return question(app, word("confirm"), {
			choice("cancel", done),
			choice("remove", function()
				home.remove(app.id)
				done()
			end),
		})
	elseif offer and offer.refusal ~= "" then
		return question(offer.app, word(offer.refusal), { choice("ok", home.decline) })
	elseif offer then
		return question(offer.app, word(if offer.updates then "newer" else "offer"), {
			choice("later", home.decline),
			choice(if offer.updates then "update" else "install", home.install),
		})
	end
	return false
end

local function today(): ui.View
	return ui.Column {
		ui.Text(clock(now.value)):font(72):evenDigits():lineLimit(1):shrinkText(0.5),
		ui.Text(ui.formatDate(now.value, "dddd, d MMMM")):font("heading"):lineLimit(1):shrinkText(0.6),
	}
		:align("leading")
		:color(INK)
end

local function head(pen: ui.Pen)
	pen:move(256, 118):curve(275, 118, 293, 120, 306, 124):curve(326, 98, 352, 72, 378, 58)
		:curve(394, 50, 406, 58, 409, 74):curve(417, 118, 412, 168, 398, 210):curve(402, 232, 418, 262, 418, 290)
		:curve(418, 350, 330, 402, 256, 402):curve(182, 402, 94, 350, 94, 290):curve(94, 262, 110, 232, 114, 210)
		:curve(100, 168, 95, 118, 103, 74):curve(106, 58, 118, 50, 134, 58):curve(160, 72, 186, 98, 206, 124)
		:curve(219, 120, 237, 118, 256, 118):close()
end

local function nose(pen: ui.Pen)
	pen:move(256, 268):curve(280, 268, 294, 276, 294, 290):curve(294, 306, 272, 320, 256, 320)
		:curve(240, 320, 218, 306, 218, 290):curve(218, 276, 232, 268, 256, 268):close()
end

local function eyes(pen: ui.Pen)
	pen:move(166, 250):curve(168, 212, 218, 212, 220, 250):move(292, 250):curve(294, 212, 344, 212, 346, 250)
end

local DOG = { width = 512, height = 420 }

local function watchdog(): ui.View
	local size = 300
	local function part(draw: (ui.Pen) -> ()): ui.View
		return ui.Path(DOG, draw):width(size):height(size * 420 / 512)
	end
	return ui.Stack {
		part(head):fill(COAT),
		part(nose):fill(PAPER_BELOW),
		part(eyes):stroke(PAPER_BELOW, 10),
	}
		:offset(70, math.min(210, ui.env.height * 0.24))
		:describe(HIDDEN)
end

local TILE, ROW_GAP, MOST_ROWS = 66, 20, 3

local function launchers(place: home.Place): ui.View
	local found: { ui.Child } = {}
	for _, app in home.apps() do
		table.insert(found, launcher(app):id(app.id))
	end
	local row = TILE + nameHeight()
	local rows = math.clamp(math.ceil(#found / 4), 1, MOST_ROWS)
	return ui.Column {
		ui.Row {
			today(),
			ui.Spacer(),
			place.key and ui.Button(ui.Icon("lock"):font(20):color(INK):padding(12), home.lock):describe({ label = word("lock") })
				or false,
		}
			:align("top")
			:padding({ top = 28 }),
		ui.Spacer(),
		ui.Group(liveCards(1, place)),
		ringing(place, math.huge),
		arrived(place),
		troubled(place),
		asked(),
		ui.Scroll("vertical", { ui.Grid(4, found):gap(ROW_GAP) })
			:frame({ minHeight = row, maxHeight = rows * (row + ROW_GAP) - ROW_GAP })
			:layoutPriority(1),
	}
		:gap(24)
		:padding({
			top = ui.env.safeTop,
			leading = 20,
			trailing = 20,
			bottom = ui.env.safeBottom + 20,
		})
		:frame({ maxWidth = math.huge, maxHeight = math.huge })
		:background(watchdog(), "topTrailing")
		:style(Launcher)
end

local GAP = 16
local adding = ui.state(false)

local function widget(placed: home.Placed): ui.View
	local whole = ui.env.width - 2 * GAP
	local half = (whole - GAP) / 2
	local app = appWith(placed.app)
	return ui.Button(
		ui.Stack {
			if placed.index then home.Widget(tostring(placed.number)) else ui.Text(word("gone")):font("footnote"):textAlign("center"):padding(12),
		}
			:frame({
				width = if placed.size == "small" then half else whole,
				height = if placed.size == "large" then whole else half,
			})
			:background("surface")
			:corner(22)
			:clip(),
		function() home.openWidget(placed) end
	)
		:describe({ group = if app then nameOf(app) else word("gone") })
		:contextMenu({
			{ label = word("remove"), icon = "delete", role = "danger", run = function() home.takeWidget(placed) end },
		})
end

local function shelves(all: { home.Placed }): { ui.Child }
	local rows: { { home.Placed } } = {}
	local open: { home.Placed }? = nil
	for _, placed in all do
		if placed.size == "small" and open then
			table.insert(open, placed)
			open = nil
		else
			local row = { placed }
			table.insert(rows, row)
			if placed.size == "small" then
				open = row
			end
		end
	end
	local found: { ui.Child } = {}
	for _, row in rows do
		local first, second = row[1], row[2]
		table.insert(found, ui.Row { widget(first), if second then widget(second) else false, ui.Spacer() }:gap(GAP):id(first.number))
	end
	return found
end

local function offered(known: home.Known): ui.View | false
	local app = appWith(known.app)
	if not app then
		return false
	end
	local sizes: { ui.Child } = {}
	for _, size in known.sizes do
		table.insert(sizes, choice(size, function()
			home.placeWidget(known, size)
			adding.value = false
		end))
	end
	return ui.Row {
		tile(app, 36),
		ui.Column {
			ui.Text(known.title):bold():lineLimit(1),
			ui.Text(nameOf(app)):font("footnote"):lineLimit(1),
			ui.Row(sizes):gap(4),
		}
			:align("leading")
			:gap(4),
		ui.Spacer(),
	}
		:gap(12)
		:padding(12)
		:background("surface")
		:corner(16)
		:id(`{known.app} {known.index}`)
end

local function board(): ui.View
	local all = home.board()
	local shown: { ui.Child } = {}
	if adding.value then
		for _, known in all.known do
			table.insert(shown, offered(known))
		end
	else
		shown = shelves(all.placed)
	end
	if #shown == 0 then
		table.insert(shown, ui.Text(word(if adding.value then "none" else "empty")):font("footnote"):color(INK))
	end
	return ui.Column {
		ui.Row {
			ui.Text(word("widgets")):font("heading"):color(INK),
			ui.Spacer(),
			choice(if adding.value then "done" else "add", function() adding.value = not adding.value end),
		},
		ui.Scroll("vertical", { ui.Column(shown):gap(GAP):align("leading"):frame({ maxWidth = math.huge, align = "leading" }) }):grow(1),
	}
		:gap(12)
		:padding({ top = ui.env.safeTop + 12, leading = GAP, trailing = GAP, bottom = ui.env.safeBottom + 20 })
		:frame({ maxWidth = math.huge, maxHeight = math.huge })
		:style(Launcher)
end

local page = ui.state(1)
local Dots = ui.PagesStyle(function(parts)
	local dots: { ui.Child } = {}
	for index = 1, parts.count do
		dots[index] = ui.Stack({}):width(6):height(6):corner(3):background(INK):opacity(if index == parts.current then 0.8 else 0.25)
	end
	return ui.Stack {
		parts.content,
		ui.Button(ui.Row(dots):gap(6):frame({ width = 48, height = 24 }), function() page.value = page.value % parts.count + 1 end)
			:describe({ label = word(if page.value == 1 then "widgets" else "apps") })
			:padding({ bottom = ui.env.safeBottom }),
	}
		:align("bottom")
end)

local function pages(place: home.Place): ui.View
	return ui.Pages(page, { launchers(place), board() }):style(Dots)
end

local SHORTEST, LONGEST = 6, 23
local entered, first = ui.state(""), ui.state(nil :: string?)
local differed = ui.state(false)

local function submit(isNew: boolean)
	local passcode = entered.value
	if #passcode < SHORTEST then
		return
	end
	entered.value = ""
	if not isNew then
		home.unlock(passcode)
	elseif not first.value then
		first.value = passcode
		differed.value = false
	else
		local isSame = first.value == passcode
		first.value = nil
		differed.value = not isSame
		if isSame then
			home.unlock(passcode)
		end
	end
end

local function waitText(seconds: number): string
	if seconds < 60 then
		return string.format(word("seconds"), seconds)
	end
	return string.format(word("minutes"), math.ceil(seconds / 60))
end

local function isChoosing(place: home.Place): boolean
	return place.lock == "new" or place.lock == "renew"
end

local function prompt(place: home.Place): string
	if place.lock == "wait" or place.lock == "checking" then
		return word("checking")
	elseif place.lock == "failed" then
		return word("failed")
	elseif isChoosing(place) then
		return word(if first.value then "again" elseif differed.value then "different" else place.lock :: string)
	elseif (place.rest or 0) > 0 then
		return string.format(word("rest"), waitText(place.rest or 0))
	end
	return word(if (place.wrong or 0) > 0 and entered.value == "" then "wrong" elseif place.renews then "now" else "enter")
end

local function isReady(place: home.Place): boolean
	return isChoosing(place) or (place.lock == "closed" and (place.rest or 0) == 0)
end

local KEYS = { "1", "2", "3", "4", "5", "6", "7", "8", "9", "delete", "0", "done" }

local function keypad(place: home.Place): ui.View
	local function press(key: string)
		local current = home.place()
		if not isReady(current) then
			return
		elseif key == "done" then
			submit(isChoosing(current))
		elseif key == "delete" then
			entered.value = string.sub(entered.value, 1, -2)
		elseif #entered.value < LONGEST then
			entered.value ..= key
		end
	end
	local keys: { ui.Child } = {}
	for _, key in KEYS do
		local isDigit = #key == 1
		local face = if isDigit
			then ui.Text(key):font(26)
			else ui.Icon(if key == "done" then "check" else "delete"):font(22)
		local can = isReady(place) and (key ~= "done" or #entered.value >= SHORTEST)
		local button = ui.Button(
			ui.Stack { face }:width(64):height(64):background(if isDigit then COAT else "clear"):corner(32),
			function() press(key) end
		):disabled(not can):opacity(if can then 1 else 0.4)
		if not isDigit then
			button = button:describe({ label = word(if key == "done" then "ok" else "delete") })
		end
		table.insert(keys, button:id(key))
	end
	return ui.Grid(3, keys):gap(10):width(240):style(Launcher)
end

local function dots(): ui.View
	local found: { ui.Child } = {}
	for index = 1, math.max(SHORTEST, #entered.value) do
		local dot = ui.Circle():width(9):height(9)
		table.insert(found, if index <= #entered.value then dot:fill(INK) else dot:stroke(INK, 1.5))
	end
	return ui.Row(found):gap(6):height(12):describe({ label = string.format(word("digits"), #entered.value) })
end

local function locked(place: home.Place): ui.View
	local isLow = ui.env.height < 700
	local rings, texts = ringing(place, if isLow then 1 else 3), arrived(place)
	local most = if rings then 0 elseif texts or isLow then 1 else 2
	return ui.Column {
		ui.Text(clock(now.value)):font(56):evenDigits():lineLimit(1):shrinkText(0.5),
		ui.Spacer(),
		ui.Group(liveCards(most, place)),
		if rings then rings:width(300) else false,
		if texts then texts:width(300) else false,
		ui.Text(prompt(place)):font("footnote"):textAlign("center"):frame({ maxWidth = 280, minHeight = math.ceil(40 * math.max(1, ui.env.textSize)) }),
		dots(),
		keypad(place),
		if place.lock == "renew"
			then ui.Button(ui.Text(word("keep")):font("footnote"):bold():color(INK):padding(8), home.keepPasscode)
			else false,
	}
		:gap(14)
		:color(INK)
		:padding({ top = ui.env.safeTop + 20, bottom = ui.env.safeBottom + 16 })
		:frame({ maxWidth = math.huge, maxHeight = math.huge })
		:onChange(`{place.lock} {isReady(place)}`, function()
			entered.value = ""
			first.value = nil
			differed.value = false
		end)
end

local function card(place: home.Card): ui.View
	local scale = ui.env.scale
	local app = appWith(place.id)
	if not app then
		return ui.Empty()
	end
	local width, height = place.width / scale, place.height / scale
	local title = ui.Row {
		ui.Button(
			ui.Row { tile(app, 20), ui.Text(nameOf(app)):font(12):bold():lineLimit(1):shrinkText(0.8), ui.Spacer() }:gap(5),
			function() home.open(app.id) end
		):grow(1),
		ui.Button(
			ui.Icon("close"):font(14):padding({ top = 9, bottom = 9, leading = 4, trailing = 4 }),
			function() home.close(app.id) end
		):describe({ label = string.format(word("close"), nameOf(app)) }),
	}
		:color(INK)
		:height(32)
	return ui.Column {
		title,
		ui.Rectangle():fill("clear"):width(width):height(height):onTap(function() home.open(app.id) end):describe(HIDDEN),
	}
		:width(width)
		:offset(place.x / scale, place.y / scale - 32)
end

local function switcher(place: home.Place): ui.View
	local cards: { ui.Child } = {}
	for _, running in place.cards do
		table.insert(cards, card(running):id(running.id))
	end
	return ui.Stack(cards)
		:align("topLeading")
		:frame({ maxWidth = math.huge, maxHeight = math.huge, align = "topLeading" })
end

return function()
	return function()
		local place = home.place()
		local app = if place.view == "app" then appWith(place.front) else nil
		local asker = appWith(place.asker)
		local paper: any = if app and place.dark
			then "black"
			elseif app then "background"
			else ui.linearGradient({ PAPER, PAPER_BELOW }, "top", "bottom")
		return ui.Stack {
			if place.view == "home"
				then pages(place)
				else false,
			if place.view == "switcher" then switcher(place) else false,
			if place.view == "lock" then locked(place) else false,
			ui.Column {
				bar(if app and asker then string.format(word("picking"), nameOf(app), nameOf(asker)) elseif app then nameOf(app) elseif place.view == "switcher" then word("running") else nil, place),
				ui.Spacer(),
				strip(if app and place.dark then "white" else "text"),
			}:color(if app and place.dark then "white" elseif app then "text" else INK),
		}
			:frame({ maxWidth = math.huge, maxHeight = math.huge })
			:background(paper)
			:ignoreSafeArea()
			:task(followTime)
	end
end
