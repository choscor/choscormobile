--!strict

local system = {}

local dates = require("@choscormobile/dates")
local task = require("@choscormobile/task")

local asked: { string } = {}
local waiting: { [number]: thread } = {}
local asks = 0
local isPicker = false
local offered: string? = nil

local function ask(kind: string, text: any, data: string?)
	if type(text) ~= "string" then
		error(`{kind} needs text, not a {type(text)}`, 3)
	end
	table.insert(asked, string.pack("<I4s4s4s4", 0, kind, text, data or ""))
end

local function request(kind: string, text: string, data: string?): { string }?
	local number = asks % 0xFFFFFFFF + 1
	asks = number
	return (task.pause(function(thread)
		waiting[number] = thread
		table.insert(asked, string.pack("<I4s4s4s4", number, kind, text, data or ""))
	end))
end

function system.answer(answered: string)
	local number: any, place: any = string.unpack("<I4", answered)
	local thread = waiting[number]
	waiting[number] = nil
	local parts: { string } = {}
	while place <= #answered do
		local part: any, after: any = string.unpack("<s4", answered, place)
		table.insert(parts, part)
		place = after
	end
	if thread then
		task.continue(thread, if #parts > 0 then parts else nil)
	end
end

local phone = {}

function phone.clipboard(): string?
	local found = request("clipboard", "")
	return found and found[1]
end

function phone.pickFile(kinds: { string }?): any
	local found = request("pickFile", table.concat(kinds or {}, " "))
	return found and { name = found[1], data = found[2] }
end

function phone.saveFile(name: string, data: string): boolean
	if type(name) ~= "string" or type(data) ~= "string" then
		error("saveFile needs a name and the data as text", 2)
	end
	return request("saveFile", name, data) ~= nil
end

function phone.pickPhotos(most: number?): { string }
	return request("pickPhotos", tostring(most or 1)) or {}
end

function phone.pickContact(): any
	local found = request("pickContact", "")
	return found and { name = found[1], phone = found[2], email = found[3] }
end

function phone.setAlarm(seconds: number?)
	if seconds == nil then
		ask("alarm", "")
	elseif type(seconds) == "number" and seconds >= 0 and seconds <= 30 * 86400 then
		ask("alarm", string.format("%d", math.ceil(seconds * 1000)))
	else
		error("setAlarm needs seconds from 0 to 30 days, or nothing", 2)
	end
end

function phone.isPicking(): boolean
	return isPicker
end

function phone.offeredFile(): string?
	return offered
end

function phone.finishSaving(keep: boolean)
	ask(if keep then "keep" else "picked", "")
end

function phone.finishPicking(picked: { name: string, phone: string?, file: string? }?)
	if not picked then
		ask("picked", "")
		return
	end
	local name: any, given: any = picked.name, picked.file or picked.phone
	if type(name) ~= "string" or type(given) ~= "string" then
		error("finishPicking needs a name with a phone or a file, or nothing", 2)
	end
	local line = string.gsub(name, "%c", " ")
	if picked.file then
		ask("picked file", line, given)
	else
		ask("picked", `{line}\n{given}`)
	end
end

function phone.getPicture(address: string): string?
	if type(address) ~= "string" then
		error("getPicture needs an address", 2)
	end
	local found = request("getPicture", address)
	return found and found[1]
end

function system.render(size: any, view: string): string?
	local found = request("render", `{size.width} {size.height}`, view)
	return found and found[1]
end

function phone.forgetPicture(name: string)
	ask("forgetPicture", name)
end
system.phone = table.freeze(phone)

local files = {}

local function fileRequest(kind: string, name: any, data: string?): { string }?
	if type(name) ~= "string" or name == "" or #name > 59 or string.find(name, "%c") then
		error("a file name is text of 1 to 59 bytes without line breaks", 3)
	end
	return request(kind, name, data)
end

function files.save(name: string, data: string): boolean
	if type(data) ~= "string" then
		error("a file holds text or bytes in a string", 2)
	end
	return fileRequest("file save", name, data) ~= nil
end

function files.read(name: string): string?
	local found = fileRequest("file read", name)
	return found and found[1]
end

function files.picture(name: string, side: number?): string?
	if side ~= nil and not (type(side) == "number" and side >= 1 and side <= 8192) then
		error("the side of a picture is a number of pixels from 1 to 8192", 2)
	end
	local found = fileRequest("file picture", name, side and string.format("%d", side))
	return found and found[1]
end

function files.delete(name: string): boolean
	return fileRequest("file delete", name) ~= nil
end

function files.list(): { { name: string, bytes: number } }
	local found = request("file list", "") or {}
	local listed = {}
	for index = 1, #found, 2 do
		table.insert(listed, { name = found[index], bytes = tonumber(found[index + 1]) or 0 })
	end
	return listed
end
system.files = table.freeze(files)

local texts = {}

function texts.send(number: string, text: string): number?
	if type(number) ~= "string" or type(text) ~= "string" then
		error("a text needs a number and words", 2)
	end
	local found = request("text send", number, text)
	return found and tonumber(found[1])
end

function texts.state(sent: number): string?
	local found = request("text state", string.format("%d", sent))
	return found and found[1]
end

function texts.next(): any
	local found = request("text next", "")
	return found
		and {
			key = tonumber(found[1]),
			from = found[2],
			at = dates.fromClock(tonumber(found[3]) or 0),
			text = found[4],
			isWhole = found[5] == "whole",
		}
end

function texts.keep(key: number): boolean
	return request("text keep", string.format("%d", key)) ~= nil
end

function texts.change(): boolean
	return request("text change", "") ~= nil
end
system.texts = table.freeze(texts)

function system.fetch(address: string, options: any): (any, string?)
	local wanted = options or {}
	local method, body, headers = wanted.method or "GET", wanted.body or "", wanted.headers or {}
	if type(address) ~= "string" or type(method) ~= "string" or type(body) ~= "string" or type(headers) ~= "table" then
		error("fetch needs an address, and if you like a method, headers and a body", 2)
	end
	local parts = { string.pack("<s4s4s4", method, body, wanted.purpose or "") }
	for name, value in headers do
		if type(name) ~= "string" or type(value) ~= "string" then
			error("the headers of fetch are names and values in text", 2)
		end
		table.insert(parts, string.pack("<s4s4", name, value))
	end
	local found = request("fetch", address, table.concat(parts))
	if not found or found[1] ~= "answered" then
		return nil, found and found[2] or "noNetwork"
	end
	local answer = { status = tonumber(found[2]), body = found[3], headers = {} :: { [string]: string }, cookies = {} :: { string } }
	for index = 4, #found, 2 do
		local name = string.lower(found[index])
		if name == "set-cookie" then
			table.insert(answer.cookies, found[index + 1])
		end
		local before = answer.headers[name]
		answer.headers[name] = if before then `{before}, {found[index + 1]}` else found[index + 1]
	end
	return table.freeze(answer), nil
end

function system.orderPage(kind: string, text: string, data: string?): { string }?
	return request(`page {kind}`, text, data)
end

local settings = {
	textSizes = table.freeze({ 85, 100, 115, 130, 150 }),
	screenTimes = table.freeze({ 15, 30, 60, 120, 300 }),
}

function settings.read(): any
	local found = request("settings read", "")
	if not found then
		return nil
	end
	local read: { [string]: any } = {}
	for name, value in string.gmatch(found[1], "(%w+)=(%S+)") do
		if value == "true" or value == "false" then
			read[name] = value == "true"
		else
			read[name] = tonumber(value) or value
		end
	end
	return read
end

function settings.change(changes: { [string]: any }): boolean
	local lines: { string } = {}
	for name, value in changes do
		table.insert(lines, `{name}={value}`)
	end
	return request("settings change", "", table.concat(lines, "\n")) ~= nil
end

function settings.changePasscode(): boolean
	return request("settings passcode", "") ~= nil
end

function settings.storage(): any
	local found = request("settings apps", "")
	if not found then
		return nil
	end
	local storage: { [string]: any } = { apps = {}, addresses = {} }
	for line in string.gmatch(found[1], "[^\n]+") do
		local kind, first, second, third, color, name, vietnamese, internet = table.unpack(string.split(line, "\t"))
		if kind == "space" then
			storage.free, storage.total, storage.version = tonumber(first), tonumber(second), third
		elseif kind == "system" then
			storage.system = { version = tonumber(first), updates = if second == "" then nil else second }
		elseif kind == "addresses" then
			storage.addresses = { v4 = if first == "" then nil else first, v6 = if second == "" then nil else second }
		else
			table.insert(storage.apps, {
				id = tonumber(first),
				size = tonumber(second),
				icon = third,
				color = color,
				name = name,
				vietnamese = vietnamese,
				canRemove = kind == "installed",
				internet = if internet == "" then nil else internet == "allowed",
			})
		end
	end
	return storage
end

function settings.removeApp(id: number): boolean
	return request("settings remove", tostring(id)) ~= nil
end
function settings.allowInternet(id: number, isAllowed: boolean): boolean
	return request("settings internet", `{id} {if isAllowed then 1 else 0}`) ~= nil
end
function settings.updateSystem(step: string, piece: string?): string?
	local found = request("settings update", step, piece)
	return found and found[1]
end
system.settings = table.freeze(settings)

for name, kind in { copy = "copy", openLink = "open", share = "share", announce = "say" } :: { [string]: string } do
	(system :: any)[name] = function(text: string)
		ask(kind, text)
	end
end

local BUZZES = { light = true, medium = true, strong = true, success = true, warning = true, failure = true }

function system.buzz(kind: string?)
	local wanted = kind or "light"
	if not (BUZZES :: any)[wanted] then
		error(`there is no buzz '{wanted}'`, 2)
	end
	ask("buzz", wanted)
end

system.ask = ask

function system.startPicking(name: string)
	isPicker = true
	offered = if name ~= "" then name else nil
end

function system.take(): string
	local taken = table.concat(asked)
	table.clear(asked)
	return taken
end

return system
