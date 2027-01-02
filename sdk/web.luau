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
local MOST_COOKIES_OF_SITE = 80
local MOST_COOKIE_BYTES = 300000
local MOST_STORED_BYTES = 640000
local MOST_BYTES_OF_ORIGIN = 300000
local MOST_ORIGINS = 100
local MOST_SESSIONS = 20
local MOST_ASKS = 1000
local LONGEST_COOKIE = 4096
local LONGEST_HISTORY = 100
local ELSEWHERE = "https://frame.invalid/"
local FRAME = 0.016
local REDRAW = 0.15
local WANTED = {
	sheet = "text/css,*/*;q=0.1",
	picture = "image/webp,image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5",
	page = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
	frame = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
}
local MONTHS = { jan = 1, feb = 2, mar = 3, apr = 4, may = 5, jun = 6, jul = 7, aug = 8, sep = 9, oct = 10, nov = 11, dec = 12 }

type Cookie = { site: string, onlyHere: boolean, path: string, name: string, value: string, ends: number?, sharing: string?, isHidden: boolean? }
type Holder = { address: string, origin: string, isOurs: boolean, above: Holder? }
type Ask = {
	document: number,
	holder: Holder,
	id: string,
	method: string,
	address: string,
	mode: string,
	credentials: string,
	redirect: string,
	headers: { [string]: string },
	body: string,
}
type Taken = { status: number, address: string, kind: string, isMoved: boolean, headers: { [string]: string }, body: string }

local SHARED_HOSTS = {
	["appspot.com"] = true,
	["azurewebsites.net"] = true,
	["blogspot.com"] = true,
	["cloudfront.net"] = true,
	["firebaseapp.com"] = true,
	["fly.dev"] = true,
	["github.io"] = true,
	["gitlab.io"] = true,
	["herokuapp.com"] = true,
	["myshopify.com"] = true,
	["netlify.app"] = true,
	["onrender.com"] = true,
	["pages.dev"] = true,
	["vercel.app"] = true,
	["web.app"] = true,
	["workers.dev"] = true,
}
local METHODS = { GET = true, HEAD = true, POST = true, PUT = true, PATCH = true, DELETE = true, OPTIONS = true }
local SIMPLE_METHODS = { GET = true, HEAD = true, POST = true }
local SIMPLE_HEADERS = { accept = true, ["accept-language"] = true, ["content-language"] = true, ["content-type"] = true }
local SIMPLE_KINDS = { ["application/x-www-form-urlencoded"] = true, ["multipart/form-data"] = true, ["text/plain"] = true }
local OWN_HEADERS = {
	["accept-charset"] = true,
	["accept-encoding"] = true,
	["access-control-request-headers"] = true,
	["access-control-request-method"] = true,
	connection = true,
	["content-length"] = true,
	cookie = true,
	cookie2 = true,
	date = true,
	dnt = true,
	expect = true,
	host = true,
	["keep-alive"] = true,
	origin = true,
	referer = true,
	["set-cookie"] = true,
	te = true,
	trailer = true,
	["transfer-encoding"] = true,
	upgrade = true,
	["user-agent"] = true,
	via = true,
}
local OPEN_HEADERS = {
	["cache-control"] = true,
	["content-encoding"] = true,
	["content-language"] = true,
	["content-length"] = true,
	["content-type"] = true,
	expires = true,
	["last-modified"] = true,
	pragma = true,
}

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
	local isShared = count > 2 and SHARED_HOSTS[`{labels[count - 1]}.{labels[count]}`]
	local isNational = isShared or (count > 2 and #labels[count] == 2 and #labels[count - 1] <= 3)
	return table.concat(labels, ".", math.max(1, count - if isNational then 2 else 1))
end

local function isWithin(host: string, site: string): boolean
	return host == site or string.sub(host, -#site - 1) == `.{site}`
end

local function originOf(address: string): string
	local place = string.match(address, "^https://([^/?#\\]+)") or ""
	place = string.gsub(place, "^.*@", "")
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

local function readCookie(text: string, address: string, isFromScript: boolean): Cookie?
	local host, path = split(address)
	local parts = string.split(text, ";")
	local name, value = string.match(parts[1], "^%s*([^=]-)%s*=%s*(.-)%s*$")
	if not name or name == "" or #text > LONGEST_COOKIE or string.find(text, "%c") then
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
		key = string.lower(key or string.match(parts[index], "^%s*(.-)%s*$") or "")
		if key == "httponly" then
			if isFromScript then
				return nil
			end
			made.isHidden = true
		elseif given == nil then
			continue
		elseif key == "domain" and given ~= "" then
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

local function trim(cookies: { Cookie }): { Cookie }
	local counts: { [string]: number } = {}
	local kept: { Cookie } = {}
	local bytes = 0
	for index = #cookies, 1, -1 do
		local cookie = cookies[index]
		local site = siteOf(cookie.site)
		local count = (counts[site] or 0) + 1
		local size = #cookie.name + #cookie.value + #cookie.path + #cookie.site + 100
		if count <= MOST_COOKIES_OF_SITE and bytes + size <= MOST_COOKIE_BYTES and #kept < MOST_COOKIES then
			counts[site] = count
			bytes += size
			table.insert(kept, cookie)
		end
	end
	for index = 1, #kept // 2 do
		local other = #kept + 1 - index
		kept[index], kept[other] = kept[other], kept[index]
	end
	return kept
end

local function keepCookies(jar: any, address: string, given: { string }, isFromScript: boolean)
	if #given == 0 then
		return
	end
	local now = seconds()
	local kept: { Cookie } = {}
	local new: { Cookie } = {}
	for _, text in given do
		local cookie = readCookie(text, address, isFromScript)
		if cookie then
			table.insert(new, cookie)
		end
	end
	if isFromScript then
		for _, old in jar.value :: { Cookie } do
			if old.isHidden then
				for index = #new, 1, -1 do
					if new[index].name == old.name and isWithin(old.site, siteOf(new[index].site)) then
						table.remove(new, index)
					end
				end
			end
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
	jar.value = trim(kept)
end

local function isShared(cookie: Cookie, isForm: boolean): boolean
	return cookie.sharing == "none" or (not isForm and cookie.sharing ~= "strict")
end

local function cookiesFor(jar: any, address: string, isFromElsewhere: boolean, isForm: boolean, isForScript: boolean?): string?
	local host, path = split(address)
	local now = seconds()
	local found: { Cookie } = {}
	for _, cookie in jar.value :: { Cookie } do
		local isHere = if cookie.onlyHere then host == cookie.site else isWithin(host, cookie.site)
		local folder = if string.sub(cookie.path, -1) == "/" then cookie.path else `{cookie.path}/`
		local isInside = path == cookie.path or string.sub(path, 1, #folder) == folder
		local isGiven = not isFromElsewhere or isShared(cookie, isForm)
		if isHere and isInside and isGiven and not (isForScript and cookie.isHidden) and (not cookie.ends or cookie.ends > now) then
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

local function holderOf(page: any, speaker: string, isOpaque: boolean): Holder?
	local found: Holder? = page.documents[tonumber(speaker)]
	if speaker == "0" then
		local address = page.address.value
		found = { address = address, origin = originOf(address), isOurs = true }
	end
	if found and isOpaque then
		return { address = found.address, origin = "null", isOurs = false, above = found.above }
	end
	return found
end

local function isMatch(source: string, origin: string, own: string): boolean
	source = string.lower(source)
	if source == "*" or source == "https:" then
		return true
	elseif source == "'self'" then
		return origin == own
	end
	local scheme, rest = string.match(source, "^(%a+)://(.*)$")
	local host, port = string.match(rest or source, "^([^/:]+):?([%d*]*)")
	local here, number = string.match(origin, "^([^:]+):?(%d*)$")
	if not host or not here or (scheme and scheme ~= "https" and scheme ~= "http") then
		return false
	end
	if port ~= "*" and (if port == "443" then "" else port) ~= number then
		return false
	end
	if string.sub(host, 1, 2) == "*." then
		return here ~= string.sub(host, 3) and isWithin(here, string.sub(host, 3))
	end
	return here == host
end

local function mayBeFramed(answer: any, own: string, above: Holder?): boolean
	local policy = string.lower(answer.headers["content-security-policy"] or "")
	local rules = {}
	for rule in string.gmatch(policy, "frame%-ancestors([^;,]*)") do
		table.insert(rules, rule)
	end
	local options = string.lower(answer.headers["x-frame-options"] or "")
	if #rules == 0 and string.find(options, "deny", 1, true) then
		return false
	elseif #rules == 0 and string.find(options, "sameorigin", 1, true) then
		rules = { "'self'" }
	end
	while above do
		for _, rule in rules do
			local isAllowed = false
			for source in string.gmatch(rule, "%S+") do
				isAllowed = isAllowed or isMatch(source, above.origin, own)
			end
			if not isAllowed then
				return false
			end
		end
		above = above.above
	end
	return true
end

local function browse(page: any, address: string, kind: string, sending: any, from: string?, holder: Holder?): (any, string)
	local site = if holder then siteOf((split(holder.address))) else ""
	local method, body = if sending then "POST" else "GET", sending and sending.body
	local language = env.values.locale
	for _ = 1, MOST_MOVES do
		address = string.gsub(address, "^[hH][tT][tT][pP]://", "https://")
		local isOurs = holder == nil or (holder.isOurs and siteOf((split(address))) == site)
		local headers: { [string]: string } = {
			Accept = (WANTED :: any)[kind] or "*/*",
			["Accept-Language"] = if language == "en" then "en" else `{language},en;q=0.8`,
		}
		if sending and method == "POST" then
			headers["Content-Type"] = sending.kind
		end
		if holder and holder.origin ~= "null" then
			headers.Referer = `https://{split(holder.address)}/`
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
			keepCookies(page.cookies, address, answer.cookies, false)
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

local function isSimpleHeader(name: string, value: string): boolean
	if not SIMPLE_HEADERS[name] or #value > 128 or string.find(value, '[%c"():<>?@%[%]{}\\]') then
		return false
	end
	local kind = string.lower(string.match(value, "^%s*([^;%s]*)") or "")
	return name ~= "content-type" or SIMPLE_KINDS[kind] == true
end

local function isSimple(ask: Ask): boolean
	if not SIMPLE_METHODS[ask.method] then
		return false
	end
	for name, value in ask.headers do
		if not isSimpleHeader(name, value) then
			return false
		end
	end
	return true
end

local function listed(text: string?): { [string]: boolean }
	local found: { [string]: boolean } = {}
	for name in string.gmatch(text or "", "[^,%s]+") do
		found[string.lower(name)] = true
	end
	return found
end

local function isAllowed(answer: any, origin: string, isSigned: boolean): boolean
	local allowed = answer.headers["access-control-allow-origin"]
	if isSigned then
		return allowed == origin and answer.headers["access-control-allow-credentials"] == "true"
	end
	return allowed == origin or allowed == "*"
end

local function mayAsk(page: any, ask: Ask, address: string, origin: string, isSigned: boolean): boolean
	local names: { string } = {}
	for name, value in ask.headers do
		if not isSimpleHeader(name, value) then
			table.insert(names, name)
		end
	end
	table.sort(names)
	local headers: { [string]: string } = {
		Accept = "*/*",
		Origin = origin,
		["Access-Control-Request-Method"] = ask.method,
	}
	if #names > 0 then
		headers["Access-Control-Request-Headers"] = table.concat(names, ",")
	end
	local answer = system.fetch(address, { method = "OPTIONS", headers = headers, purpose = "browse part" })
	if not answer or answer.status < 200 or answer.status > 299 or not isAllowed(answer, origin, isSigned) then
		return false
	end
	local methods = listed(answer.headers["access-control-allow-methods"])
	local allowed = listed(answer.headers["access-control-allow-headers"])
	local isAnyMethod = methods["*"] and not isSigned
	if not SIMPLE_METHODS[ask.method] and not isAnyMethod and not methods[string.lower(ask.method)] then
		return false
	end
	for _, name in names do
		local isAny = allowed["*"] and not isSigned and name ~= "authorization"
		if not isAny and not allowed[name] then
			return false
		end
	end
	return true
end

local function shown(answer: any, isOpen: boolean, isSigned: boolean): { [string]: string }
	local also = listed(answer.headers["access-control-expose-headers"])
	local found: { [string]: string } = {}
	for name, value in answer.headers do
		local isShown = isOpen or OPEN_HEADERS[name] or also[name] or (also["*"] and not isSigned)
		if isShown and name ~= "set-cookie" and name ~= "set-cookie2" then
			found[name] = value
		end
	end
	return found
end

local function carryOut(page: any, ask: Ask): Taken?
	local holder = ask.holder
	local home = holder.origin
	if not METHODS[ask.method] then
		return nil
	end
	local owner = if home == "null" then home else `https://{home}`
	local address = clean(ask.address)
	local isSpoiled, isMoved = false, false
	local headers: { [string]: string } = {}
	for name, value in ask.headers do
		if not OWN_HEADERS[name] and not string.find(name, "^sec%-") and not string.find(name, "^proxy%-") then
			headers[name] = value
		end
	end
	ask.headers = headers
	for _ = 1, MOST_MOVES do
		address = string.gsub(address, "^[hH][tT][tT][pP]://", "https://")
		local place = originOf(address)
		local isCross = isSpoiled or place ~= home
		if place == "" or (isCross and (ask.mode == "same-origin" or string.find(address, "^https://[^/?#]*@"))) then
			return nil
		end
		local isPlain = isCross and ask.mode == "no-cors"
		local isSigned = ask.credentials == "include" or (ask.credentials == "same-origin" and not isCross)
		local origin = if isSpoiled then "null" else owner
		if isPlain and not isSimple(ask) then
			return nil
		end
		if isCross and not isPlain and not isSimple(ask) and not mayAsk(page, ask, address, origin, isSigned) then
			return nil
		end
		local sent: { [string]: string } = table.clone(ask.headers)
		sent["accept-language"] = sent["accept-language"]
			or (if env.values.locale == "en" then "en" else `{env.values.locale},en;q=0.8`)
		if home ~= "null" then
			sent.referer = `{owner}/`
		end
		if (isCross and not isPlain) or (ask.method ~= "GET" and ask.method ~= "HEAD") then
			sent.origin = origin
		end
		local isOurs = isSigned and holder.isOurs and siteOf((split(address))) == siteOf((split(`{owner}/`)))
		if isOurs then
			sent.cookie = cookiesFor(page.cookies, address, isSpoiled, ask.method == "POST") :: any
		end
		local hasBody = ask.method == "POST" or ask.method == "PUT" or ask.method == "PATCH"
		local answer = system.fetch(address, {
			method = ask.method,
			headers = sent,
			body = if hasBody then ask.body else nil,
			purpose = "browse part",
		})
		if not answer then
			return nil
		end
		if isOurs then
			keepCookies(page.cookies, address, answer.cookies, false)
		end
		if isCross and not isPlain and not isAllowed(answer, origin, isSigned) then
			return nil
		end
		local status, target = answer.status, answer.headers.location
		if status < 301 or (status > 303 and status ~= 307 and status ~= 308) or not target then
			if isPlain then
				return { status = 200, address = "", kind = "opaque", isMoved = false, headers = {}, body = "" }
			end
			return {
				status = status,
				address = address,
				kind = if isCross then "cors" else "basic",
				isMoved = isMoved,
				headers = shown(answer, not isCross, isSigned),
				body = answer.body,
			}
		end
		local moved = ask.redirect == "follow" and join(address, target)
		if not moved then
			return nil
		end
		if (status == 303 and ask.method ~= "HEAD") or (status < 303 and ask.method == "POST") then
			ask.method = "GET"
			for name in ask.headers do
				if string.find(name, "^content%-") then
					ask.headers[name] = nil
				end
			end
		end
		if originOf(moved) ~= place then
			isSpoiled = isSpoiled or isCross
			ask.headers.authorization = nil
		end
		address, isMoved = moved, true
	end
	return nil
end

local function visible(page: any, holder: Holder?): string
	if holder and not holder.isOurs then
		return ""
	end
	return cookiesFor(page.cookies, if holder then holder.address else page.address.value, false, false, true) or ""
end

local function storedFor(page: any, origin: string): string
	for _, known in page.stored.value do
		if known.origin == origin then
			return known.data
		end
	end
	return ""
end

local function store(page: any, origin: string, data: string)
	local kept = {}
	local bytes = #data
	for index = #page.stored.value, 1, -1 do
		local known = page.stored.value[index]
		bytes += #known.data + #known.origin
		if known.origin ~= origin then
			if bytes > MOST_STORED_BYTES or #kept >= MOST_ORIGINS then
				break
			end
			table.insert(kept, 1, known)
		else
			bytes -= #known.data + #known.origin
		end
	end
	if data ~= "" then
		table.insert(kept, { origin = origin, data = data })
	end
	page.stored.value = kept
end

local function storeSession(page: any, origin: string, data: string)
	local sessions = page.sessions
	for index, known in sessions do
		if known.origin == origin then
			table.remove(sessions, index)
			break
		end
	end
	table.insert(sessions, { origin = origin, data = data })
	if #sessions > MOST_SESSIONS then
		table.remove(sessions, 1)
	end
end

local function sessionFor(page: any, origin: string): string
	for _, known in page.sessions do
		if known.origin == origin then
			return known.data
		end
	end
	return ""
end

local function plainLine(text: string): string
	return (string.gsub(text, "%c", " "))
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

local function openFrame(page: any, job: any)
	local turn = page.turn
	local above: Holder = job.holder
	local asker = if job.isOpaque then table.clone(above) else above
	asker.isOurs = asker.isOurs and not job.isOpaque
	local answer, reached = browse(page, job.address, "frame", job.sending, above.address, asker)
	if page.turn ~= turn then
		return
	end
	local origin = if answer then originOf(reached) else ""
	if not answer or origin == "" or not mayBeFramed(answer, origin, above) then
		order(page, "frame", `{job.frame}\n0\n\nfailed\n\n\n0 0`)
		return
	end
	local isOurs = asker.isOurs and siteOf((split(reached))) == siteOf((split(above.address)))
	local holder: Holder = {
		address = reached,
		origin = if job.isOpaque then "null" else origin,
		isOurs = isOurs,
		above = above,
	}
	page.lastDocument += 1
	page.documents[page.lastDocument] = holder
	local stored = if isOurs then storedFor(page, origin) else ""
	local session = if isOurs then sessionFor(page, origin) else ""
	order(
		page,
		"frame",
		table.concat({
			tostring(job.frame),
			tostring(page.lastDocument),
			plainLine(answer.headers["content-type"] or ""),
			plainLine(answer.headers["content-encoding"] or ""),
			plainLine(reached),
			plainLine(visible(page, holder)),
			`{#stored} {#session}`,
		}, "\n"),
		stored .. session .. answer.body
	)
end

local function work(page: any)
	local turn = page.turn
	page.working += 1
	while page.turn == turn and #page.jobs > 0 do
		local job = table.remove(page.jobs, 1) :: any
		if job.kind == "frame" then
			openFrame(page, job)
			if page.turn ~= turn then
				return
			end
			redraw(page)
			continue
		end
		local holder: Holder = job.holder
		local answer, reached = browse(page, job.address, job.kind, nil, nil, holder)
		if page.turn ~= turn then
			return
		end
		local isGood = answer and answer.status >= 200 and answer.status < 300
		local packing = if isGood then answer.headers["content-encoding"] or "" else "failed"
		local owner = if isGood and originOf(reached) == holder.origin then "own" else "other"
		order(page, "give", `{job.document}\n{job.kind}\n{packing}\n{job.address}\n{owner}`, if isGood then answer.body else "")
		if page.turn ~= turn then
			return
		end
		if job.kind == "sheet" and job.document == 0 then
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

local function answerAsks(page: any)
	local turn = page.turn
	page.asking += 1
	while page.turn == turn and #page.asks > 0 do
		local ask = table.remove(page.asks, 1) :: Ask
		local found = carryOut(page, ask)
		if page.turn ~= turn then
			return
		end
		local taken: Taken = found or { status = 0, address = "", kind = "error", isMoved = false, headers = {}, body = "" }
		local lines = {
			tostring(ask.document),
			ask.id,
			tostring(taken.status),
			"",
			plainLine(taken.address),
			taken.kind,
			if taken.isMoved then "yes" else "no",
			plainLine(visible(page, ask.holder)),
			plainLine(taken.headers["content-encoding"] or ""),
		}
		for name, value in taken.headers do
			if name ~= "content-encoding" then
				table.insert(lines, plainLine(`{name}: {value}`))
			end
		end
		order(page, "answer", table.concat(lines, "\n"), taken.body)
	end
	if page.turn == turn then
		page.asking -= 1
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
	page.asks, page.asking = {}, 0
	page.documents, page.lastDocument = {}, 0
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
	page.document = false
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
		local origin = originOf(reached)
		local stored, session = storedFor(page, origin), sessionFor(page, origin)
		found = system.orderPage(
			if isSame then "open" else "open elsewhere",
			table.concat({
				`{page.size.width} {page.size.height}`,
				`{env.values.theme} {env.clock.zone} {env.values.locale}`,
				string.format("%.1f", place or 0),
				(string.gsub(answer.headers["content-type"] or "", "%c", " ")),
				(string.gsub(answer.headers["content-encoding"] or "", "%c", " ")),
				plainLine(reached),
				plainLine(visible(page)),
				`{#stored} {#session}`,
			}, "\n"),
			stored .. session .. answer.body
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
		local document, holder = 0, holderOf(page, "0", false)
		local from = page.address.value
		if wish == "inside" then
			document = tonumber(take()) or 0
			holder = holderOf(page, take(), take() == "yes")
			wish = take()
		elseif wish == "leave" then
			from = ELSEWHERE
			wish = take()
		end
		if not holder then
			fail(page, "stopped")
			return
		end
		if wish == "fetch" then
			local job = { kind = take(), address = take(), document = document, holder = holder }
			if job.kind == "frame" then
				fail(page, "stopped")
				return
			elseif job.kind == "sheet" and document == 0 then
				page.sheets += 1
				table.insert(page.jobs, 1, job)
			else
				table.insert(page.jobs, job)
			end
		elseif wish == "load" then
			local frame, speaker, isOpaque = tonumber(take()) or 0, take(), take() == "yes"
			local above = holderOf(page, speaker, false)
			local address, kind, body = take(), take(), take()
			if not above or #page.jobs >= MOST_ASKS then
				fail(page, "stopped")
				return
			end
			table.insert(page.jobs, {
				kind = "frame",
				frame = frame,
				holder = above,
				isOpaque = isOpaque,
				address = address,
				sending = if kind == "" then nil else { kind = kind, body = body },
			})
		elseif wish == "open" then
			local address = take()
			if string.find(address, "^https?:") then
				visit(page, address, nil, from)
				return
			end
			system.openLink(address)
		elseif wish == "send" then
			local address = take()
			visit(page, address, { kind = take(), body = take() }, from)
			return
		elseif wish == "type" then
			page.words.value = take()
			page.typing.value = { secure = take() == "yes", multiline = take() == "yes", kind = take() }
			page.isFocused.value = true
		elseif wish == "stop typing" then
			page.typing.value = false
		elseif wish == "ask" then
			local ask: Ask = {
				document = document,
				holder = holder,
				id = take(),
				method = take(),
				address = take(),
				mode = take(),
				credentials = take(),
				redirect = take(),
				headers = {},
				body = "",
			}
			for name, value in string.gmatch(take(), "([^:\n]+): ([^\n]*)") do
				ask.headers[string.lower(name)] = value
			end
			ask.body = take()
			if #page.asks >= MOST_ASKS then
				fail(page, "stopped")
				return
			end
			table.insert(page.asks, ask)
		elseif wish == "keep" then
			local shelf, data = take(), take()
			local origin = holder.origin
			local isTwin = document ~= 0 and origin == originOf(page.address.value)
			if #data > MOST_BYTES_OF_ORIGIN or origin == "" or isTwin or not holder.isOurs then
				continue
			end
			if shelf == "local" then
				store(page, origin, data)
			else
				storeSession(page, origin, data)
			end
		elseif wish == "cookie" then
			local text = take()
			if holder.isOurs then
				keepCookies(page.cookies, holder.address, { text }, true)
			end
		elseif document ~= 0 then
			fail(page, "stopped")
			return
		elseif wish == "rename" then
			local address, isNew = clean(take()), take() == "yes"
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
	while page.asking < MOST_AT_ONCE and #page.asks > 0 do
		local before = page.asking
		task.start(function()
			answerAsks(page)
		end)
		if page.asking == before then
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
	self.asks, self.asking = {}, 0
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
		stored = given.stored or reactive.state({}),
		sessions = {},
		asks = {},
		documents = {},
		lastDocument = 0,
		asking = 0,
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
						task.start(function()
							order(page, "tick", "")
						end)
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
