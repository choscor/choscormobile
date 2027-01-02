--!strict

local controls = require("@choscormobile/controls")
local dates = require("@choscormobile/dates")
local env = require("@choscormobile/env")
local reactive = require("@choscormobile/reactive")
local system = require("@choscormobile/system")
local task = require("@choscormobile/task")
local view = require("@choscormobile/view")
local words = require("@choscormobile/words")

local web = {}

local PICTURE = "web page"
local WHOLE = { maxWidth = math.huge, maxHeight = math.huge }
local MOST_MOVES = 10
local MOST_AT_ONCE = 6
local MOST_COOKIES = 500
local LONGEST_COOKIE = 4096
local LONGEST_HISTORY = 100
local FRAME = 0.016
local REDRAW = 0.15
local WANTED = {
	sheet = "text/css,*/*;q=0.1",
	picture = "image/webp,image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5",
	page = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
}
local MONTHS = { jan = 1, feb = 2, mar = 3, apr = 4, may = 5, jun = 6, jul = 7, aug = 8, sep = 9, oct = 10, nov = 11, dec = 12 }

type Cookie = { site: string, onlyHere: boolean, path: string, name: string, value: string, ends: number?, sharing: string? }

local held: any = nil

local function split(address: string): (string, string)
	local host, rest = string.match(address, "^https://([^/?#]+)([^?#]*)")
	local name = string.lower(string.match(host or "", "^[^@]*@(.*)$") or host or "")
	return string.gsub(name, ":%d+$", ""), if rest == nil or rest == "" then "/" else rest
end

local function siteOf(host: string): string
	if string.find(host, "^[%d.]+$") or string.find(host, "[", 1, true) then
		return host
	end
	local labels = string.split(host, ".")
	local count = #labels
	local isNational = count > 2 and #labels[count] == 2 and #labels[count - 1] <= 3
	return table.concat(labels, ".", math.max(1, count - if isNational then 2 else 1))
end

local function isWithin(host: string, site: string): boolean
	return host == site or string.sub(host, -#site - 1) == `.{site}`
end

local function originOf(address: string): string
	local place = string.match(address, "^https://([^/?#]+)") or ""
	return (string.gsub(string.lower(place), ":443$", ""))
end

local function seconds(): number
	return math.floor((env.clock.at + task.clock - env.clock.since) / 1000)
end

local function readTime(text: string): number?
	local day, month, year, hour, minute, second = string.match(text, "(%d+)[%s-](%a+)[%s-](%d+)%s+(%d+):(%d+):(%d+)")
	local number = MONTHS[string.lower(month or "")]
	if not number then
		return nil
	end
	local full: number = tonumber(year) :: number
	if full < 100 then
		full += if full < 70 then 2000 else 1900
	end
	if full < 1970 then
		return 0
	end
	local first = dates.date({ year = 1970, month = 1, day = 1 })
	local days = dates.between(first, dates.date({ year = math.min(full, 2100), month = number, day = 1 })) / 86400 + tonumber(day) :: number - 1
	return days * 86400 + tonumber(hour) :: number * 3600 + tonumber(minute) :: number * 60 + tonumber(second) :: number
end

local function readCookie(text: string, address: string): Cookie?
	local host, path = split(address)
	local parts = string.split(text, ";")
	local name, value = string.match(parts[1], "^%s*([^=]-)%s*=%s*(.-)%s*$")
	if not name or name == "" or #text > LONGEST_COOKIE then
		return nil
	end
	local made: Cookie = {
		site = host,
		onlyHere = true,
		path = string.match(path, "^(/.*)/[^/]*$") or "/",
		name = name,
		value = value,
	}
	for index = 2, #parts do
		local key, given = string.match(parts[index], "^%s*([^=]-)%s*=%s*(.-)%s*$")
		key = string.lower(key or "")
		if key == "domain" and given ~= "" then
			local site = string.lower((string.gsub(given, "^%.", "")))
			if not isWithin(host, site) or not isWithin(site, siteOf(host)) then
				return nil
			end
			made.site, made.onlyHere = site, false
		elseif key == "samesite" then
			made.sharing = string.lower(given)
		elseif key == "path" and string.sub(given, 1, 1) == "/" then
			made.path = given
		elseif key == "max-age" and tonumber(given) then
			made.ends = seconds() + tonumber(given) :: number
		elseif key == "expires" and not made.ends then
			made.ends = readTime(given)
		end
	end
	local isSafe = string.find(name, "^__[Hh]ost%-") == nil or (made.onlyHere and made.path == "/")
	return if isSafe then made else nil
end

local function keepCookies(jar: any, address: string, given: { string })
	if #given == 0 then
		return
	end
	local now = seconds()
	local kept: { Cookie } = {}
	local new: { Cookie } = {}
	for _, text in given do
		local cookie = readCookie(text, address)
		if cookie then
			table.insert(new, cookie)
		end
	end
	local function isReplaced(old: Cookie, from: number): boolean
		for index = from, #new do
			local cookie = new[index]
			if cookie.name == old.name and cookie.site == old.site and cookie.path == old.path then
				return true
			end
		end
		return false
	end
	for _, cookie in jar.value :: { Cookie } do
		if not isReplaced(cookie, 1) and (not cookie.ends or cookie.ends > now) then
			table.insert(kept, cookie)
		end
	end
	for index, cookie in new do
		if not isReplaced(cookie, index + 1) and (not cookie.ends or cookie.ends > now) then
			table.insert(kept, cookie)
		end
	end
	while #kept > MOST_COOKIES do
		table.remove(kept, 1)
	end
	jar.value = kept
end

local function isShared(cookie: Cookie, isForm: boolean): boolean
	return cookie.sharing == "none" or (not isForm and cookie.sharing ~= "strict")
end

local function cookiesFor(jar: any, address: string, isFromElsewhere: boolean, isForm: boolean): string?
	local host, path = split(address)
	local now = seconds()
	local found: { Cookie } = {}
	for _, cookie in jar.value :: { Cookie } do
		local isHere = if cookie.onlyHere then host == cookie.site else isWithin(host, cookie.site)
		local folder = if string.sub(cookie.path, -1) == "/" then cookie.path else `{cookie.path}/`
		local isInside = path == cookie.path or string.sub(path, 1, #folder) == folder
		local isGiven = not isFromElsewhere or isShared(cookie, isForm)
		if isHere and isInside and isGiven and (not cookie.ends or cookie.ends > now) then
			table.insert(found, cookie)
		end
	end
	if #found == 0 then
		return nil
	end
	table.sort(found, function(left: Cookie, right: Cookie)
		return #left.path > #right.path
	end)
	local lines = {}
	for index, cookie in found do
		lines[index] = `{cookie.name}={cookie.value}`
	end
	return table.concat(lines, "; ")
end

local function join(base: string, target: string): string?
	local found = system.orderPage("join", `{base}\n{target}`)
	return found and found[1]
end

local function clean(address: string): string
	local found = system.orderPage("clean", address)
	return if found then found[1] else address
end

local function browse(page: any, address: string, kind: string, sending: any, from: string?): (any, string)
	local site = siteOf((split(page.address.value)))
	local method, body = if sending then "POST" else "GET", sending and sending.body
	local language = env.values.locale
	for _ = 1, MOST_MOVES do
		address = string.gsub(address, "^[hH][tT][tT][pP]://", "https://")
		local isOurs = kind == "page" or siteOf((split(address))) == site
		local headers: { [string]: string } = {
			Accept = (WANTED :: any)[kind] or "*/*",
			["Accept-Language"] = if language == "en" then "en" else `{language},en;q=0.8`,
		}
		if sending and method == "POST" then
			headers["Content-Type"] = sending.kind
		end
		if kind ~= "page" then
			headers.Referer = `https://{split(page.address.value)}/`
		end
		local isFromElsewhere = from ~= nil and siteOf((split(from))) ~= siteOf((split(address)))
		if isOurs then
			headers.Cookie = cookiesFor(page.cookies, address, isFromElsewhere, method == "POST") :: any
		end
		local answer, reason = system.fetch(address, {
			method = method,
			headers = headers,
			body = if method == "POST" then body else nil,
			purpose = if kind == "page" then "browse" else "browse part",
		})
		if not answer then
			return nil, reason or "noNetwork"
		end
		if isOurs then
			keepCookies(page.cookies, address, answer.cookies)
		end
		local target = answer.headers.location
		if answer.status < 300 or answer.status > 308 or not target then
			return answer, address
		end
		if answer.status <= 303 then
			method = "GET"
		end
		local moved = join(address, target)
		if not moved then
			return nil, "damaged"
		end
		local isLeaving = siteOf((split(moved))) ~= siteOf((split(address)))
		address = if kind == "page" and isLeaving then clean(moved) else moved
	end
	return nil, "damaged"
end

local hear: (any, { string }?) -> ()

local function order(page: any, kind: string, text: string, data: string?)
	if held == page then
		local turn = page.turn
		local found = system.orderPage(kind, text, data)
		if page.turn == turn and held == page then
			hear(page, found)
		end
	end
end

local function redraw(page: any)
	if page.sheets > 0 or page.isDrawing then
		return
	end
	local turn = page.turn
	page.isDrawing = true
	task.start(function()
		if page.hasDrawn and #page.jobs + page.working > 0 then
			task.wait(REDRAW)
		end
		if page.turn ~= turn then
			return
		end
		page.isDrawing = false
		order(page, "draw", "")
		if page.turn == turn then
			page.isLoading.value = #page.jobs + page.working > 0
		end
	end)
end

local function work(page: any)
	local turn = page.turn
	page.working += 1
	while page.turn == turn and #page.jobs > 0 do
		local job = table.remove(page.jobs, 1) :: any
		local answer = browse(page, job.address, job.kind)
		if page.turn ~= turn then
			return
		end
		local isGood = answer and answer.status >= 200 and answer.status < 300
		local packing = if isGood then answer.headers["content-encoding"] or "" else "failed"
		order(page, "give", `{job.kind}\n{packing}\n{job.address}`, if isGood then answer.body else "")
		if page.turn ~= turn then
			return
		end
		if job.kind == "sheet" then
			page.sheets -= 1
		end
		if #page.jobs > 0 or page.working > 1 then
			redraw(page)
		end
	end
	if page.turn == turn then
		page.working -= 1
		if page.working == 0 then
			redraw(page)
		end
	end
end

local function glide(page: any)
	if page.isGliding then
		return
	end
	page.isGliding = true
	task.start(function()
		while page.glides do
			task.wait(FRAME)
			order(page, "glide", "")
		end
		page.isGliding = false
	end)
end

local function wake(page: any, wait: number?)
	page.alarm += 1
	if not wait or env.values.phase ~= "active" then
		return
	end
	local alarm = page.alarm
	task.start(function()
		task.wait(math.max(wait / 1000, FRAME))
		if page.alarm == alarm then
			order(page, "tick", "")
		end
	end)
end

local function forget(page: any)
	page.turn += 1
	page.alarm += 1
	page.jobs, page.working, page.sheets = {}, 0, 0
	page.isDrawing, page.hasDrawn, page.glides = false, false, false
	page.latest, page.isLifted = nil, false
	page.typing.value, page.choosing.value = false, false
end

local function fail(page: any, reason: string)
	forget(page)
	page.isShown.value, page.isLoading.value = false, false
	page.site = nil
	page.failure.value = reason
end

local function open(page: any, address: string, sending: any, place: number?, from: string?)
	forget(page)
	local turn = page.turn
	page.isLoading.value, page.failure.value = true, false
	page.address.value = address
	while page.size == nil do
		task.wait(FRAME)
	end
	local answer, reached = browse(page, address, "page", sending, from)
	if page.turn ~= turn then
		return
	end
	local fragment = string.match(address, "#.*$") or ""
	local found = nil
	if answer then
		if not string.find(reached, "#", 1, true) then
			reached ..= fragment
		end
		page.address.value = reached
		held = page
		local site = siteOf((split(reached)))
		local isSame = site == page.site
		page.site = site
		found = system.orderPage(
			if isSame then "open" else "open elsewhere",
			table.concat({
				`{page.size.width} {page.size.height}`,
				`{env.values.theme} {env.clock.zone} {env.values.locale}`,
				string.format("%.1f", place or 0),
				(string.gsub(answer.headers["content-type"] or "", "%c", " ")),
				(string.gsub(answer.headers["content-encoding"] or "", "%c", " ")),
				reached,
			}, "\n"),
			answer.body
		)
		if page.turn ~= turn then
			return
		end
	end
	if not found or found[1] == "lost" then
		fail(page, if found then "stopped" elseif answer then "unknownKind" else reached)
		return
	end
	page.document = turn
	page.history[page.at] = { address = reached, place = place or 0, document = turn }
	hear(page, found)
	if #page.jobs == 0 and page.working == 0 then
		page.isLoading.value = false
	end
end

local function leaveFrom(page: any)
	for index = #page.history, page.at + 1, -1 do
		table.remove(page.history, index)
	end
	if #page.history >= LONGEST_HISTORY then
		table.remove(page.history, 1)
	end
	page.at = #page.history + 1
	page.canGoBack.value, page.canGoForward.value = page.at > 1, false
end

local function visit(page: any, address: string, sending: any, from: string?)
	if page.at > 0 and page.failure.value then
		page.at -= 1
	end
	leaveFrom(page)
	page.history[page.at] = { address = address, place = 0 }
	task.start(function()
		open(page, clean(address), sending, nil, from)
	end)
end

local function go(page: any, by: number)
	local entry = page.history[page.at + by]
	if not entry then
		return
	end
	page.at += by
	page.canGoBack.value, page.canGoForward.value = page.at > 1, page.at < #page.history
	if by ~= 0 and entry.document == page.document and held == page and not page.failure.value then
		page.address.value = entry.address
		task.start(function()
			order(page, "travel", `{by}\n{string.format("%.1f", entry.place)}\n{entry.address}`)
		end)
		return
	end
	task.start(function()
		open(page, entry.address, nil, entry.place)
	end)
end

function hear(page: any, found: { string }?)
	if not found or page.failure.value then
		return
	end
	if found[1] == "lost" then
		fail(page, "stopped")
		return
	end
	if found[1] == "gone" then
		go(page, 0)
		return
	end
	page.glides = found[1] == "glides"
	wake(page, tonumber(string.match(found[1], "^wakes (%d+)$")))
	if found[2] == "drawn" then
		page.hasDrawn = true
		page.isShown.value = true
	end
	local entry = page.history[page.at]
	if entry and page.hasDrawn and not page.isLoading.value then
		entry.place = tonumber(found[3]) or 0
	end
	page.title.value = found[4]
	local at = 5
	local function take(): string
		at += 1
		return found[at - 1]
	end
	while at <= #found do
		local wish = take()
		if wish == "fetch" then
			local job = { kind = take(), address = take() }
			if job.kind == "sheet" then
				page.sheets += 1
				table.insert(page.jobs, 1, job)
			else
				table.insert(page.jobs, job)
			end
		elseif wish == "open" then
			local address = take()
			if string.find(address, "^https?:") then
				visit(page, address, nil, page.address.value)
				return
			end
			system.openLink(address)
		elseif wish == "send" then
			local address = take()
			visit(page, address, { kind = take(), body = take() }, page.address.value)
			return
		elseif wish == "type" then
			page.words.value = take()
			page.typing.value = { secure = take() == "yes", multiline = take() == "yes", kind = take() }
			page.isFocused.value = true
		elseif wish == "stop typing" then
			page.typing.value = false
		elseif wish == "rename" then
			local address, isNew = take(), take() == "yes"
			if originOf(address) ~= originOf(page.address.value) then
				fail(page, "stopped")
				return
			end
			page.address.value = address
			if isNew then
				leaveFrom(page)
				page.history[page.at] = { address = address, place = 0, document = page.document }
			elseif page.history[page.at] then
				page.history[page.at].address = address
			end
		elseif wish == "reload" then
			go(page, 0)
			return
		elseif wish == "go" then
			go(page, tonumber(take()) :: number)
			return
		elseif wish == "choose" then
			local chosen, count = tonumber(take()) :: number, tonumber(take()) :: number
			local options = {}
			for index = 1, count do
				options[index] = { index = index, label = take(), chosen = index == chosen }
			end
			page.options = options
			page.choosing.value = true
		end
	end
	while page.working < MOST_AT_ONCE and #page.jobs > 0 do
		page.isLoading.value = true
		local before = page.working
		task.start(function()
			work(page)
		end)
		if page.working == before then
			break
		end
	end
	if page.glides then
		glide(page)
	end
end

local methods = {}
local meta = { __index = methods }

function methods.load(self: any, address: string)
	if type(address) ~= "string" then
		error("load needs an address", 2)
	end
	visit(self, address)
end

function methods.reload(self: any)
	if self.at > 0 then
		go(self, 0)
	end
end

function methods.stop(self: any)
	self.turn += 1
	self.jobs, self.working, self.sheets, self.isDrawing = {}, 0, 0, false
	self.isLoading.value = false
end

function methods.back(self: any)
	go(self, -1)
end

function methods.forward(self: any)
	go(self, 1)
end

function methods.goToTop(self: any)
	task.start(function()
		order(self, "top", "")
	end)
end

function web.webPage(options: any): any
	local given = options or {}
	return setmetatable({
		address = reactive.state(""),
		title = reactive.state(""),
		failure = reactive.state(false :: any),
		isLoading = reactive.state(false),
		canGoBack = reactive.state(false),
		canGoForward = reactive.state(false),
		cookies = given.cookies or reactive.state({}),
		isShown = reactive.state(false),
		typing = reactive.state(false :: any),
		choosing = reactive.state(false),
		isFocused = reactive.state(false),
		words = reactive.state(""),
		options = {},
		history = {},
		jobs = {},
		at = 0,
		turn = 0,
		alarm = 0,
		working = 0,
		sheets = 0,
	}, meta) :: any
end

local function drag(page: any, now: any, ended: boolean)
	page.latest = now
	page.isLifted = ended
	if page.isDragging then
		return
	end
	page.isDragging = true
	task.start(function()
		while page.latest or page.isLifted do
			local latest = page.latest
			if latest then
				page.latest = nil
				order(page, "drag", string.format("%.2f %.2f %.2f %.2f", latest.start.x, latest.start.y, latest.at.x, latest.at.y))
			else
				page.isLifted = false
				order(page, "lift", "")
			end
		end
		page.isDragging = false
	end)
end

local BOARDS: { [string]: string } = { email = "email", tel = "phone", url = "address", number = "number", numeric = "digits", decimal = "number" }

local function typingBar(page: any): any
	local typing = page.typing.value
	local text = reactive.part(function()
		return page.words.value
	end, function(now: string)
		if now ~= page.words.value then
			page.words.value = now
			task.start(function()
				order(page, "write", now)
			end)
		end
	end)
	local function finish(kind: string)
		page.typing.value = false
		task.start(function()
			order(page, kind, "")
		end)
	end
	local field = controls
		.TextField("", text, { secure = typing.secure, multiline = typing.multiline })
		:focused(page.isFocused)
		:keyboard(BOARDS[typing.kind] or "default")
		:submitLabel(if typing.kind == "search" then "search" else "go")
		:onSubmit(function()
			finish("enter")
		end)
		:frame({ maxWidth = math.huge })
	return controls
		.Row({
			field,
			controls.Button(words("Done"), function()
				finish("stop typing")
			end),
		})
		:gap(12)
		:padding(10)
		:background("surface")
end

local WebView = view.component(function(props)
	local page = props.page
	local function resize(size: any)
		local old = page.size
		if old and old.width == size.width and old.height == size.height then
			return
		end
		page.size = { width = size.width, height = size.height }
		task.start(function()
			order(page, "size", `{size.width} {size.height}`)
		end)
	end
	return function()
		local body = controls.Measured(function(size: any)
			return controls
				.Stack({
					if page.isShown.value then controls.Picture(PICTURE, { fit = "stretch" }):frame(size) else false,
				})
				:frame(WHOLE)
				:align("topLeading")
				:background("white")
				:clip()
				:task(function()
					resize(size)
					if env.values.phase == "active" and page.isShown.value then
						order(page, "tick", "")
					end
				end, `{size.width} {size.height} {env.values.phase}`)
				:onDrag(function(now, ended)
					drag(page, now, ended)
				end)
				:describe({ label = page.title.value, role = "plain" })
		end)
		local parts = { body }
		if page.typing.value then
			parts[2] = typingBar(page)
		end
		return controls.Column(parts):frame(WHOLE):sheet(page.choosing, function()
			return controls.List(page.options, function(option: any)
				return option.index
			end, function(option: any)
				return controls.Button(
					controls.Row({
						controls.Text(option.label),
						controls.Spacer(),
						if option.chosen then controls.Icon("check") else false,
					}):padding(12),
					function()
						page.choosing.value = false
						order(page, "choose", tostring(option.index))
					end
				)
			end)
		end)
	end
end)

function web.WebView(page: any): any
	if type(page) ~= "table" or getmetatable(page) ~= meta then
		error("WebView needs a page from ui.webPage", 2)
	end
	return WebView({ page = page })
end

return web
