--!strict

local system = {}

local task = require("@choscormobile/task")

local asked: { string } = {}
local waiting: { [number]: thread } = {}
local asks = 0
local isPicker = false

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

function phone.isPicking(): boolean
	return isPicker
end

function phone.finishPicking(picked: { name: string, phone: string }?)
	if not picked then
		ask("picked", "")
		return
	elseif type(picked) ~= "table" or type(picked.name) ~= "string" or type(picked.phone) ~= "string" then
		error("finishPicking needs a name and a phone as text, or nothing", 2)
	end
	local name = string.gsub(picked.name, "%c", " ")
	ask("picked", `{name}\n{picked.phone}`)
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

function system.startPicking()
	isPicker = true
end

function system.take(): string
	local taken = table.concat(asked)
	table.clear(asked)
	return taken
end

return system
