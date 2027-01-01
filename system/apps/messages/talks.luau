--!strict
local numbers = require("./shared/numbers")
local slots = require("./shared/slots")
local ui = require("@choscormobile/ui")

export type Message = { read text: string, read at: ui.Date, read state: "waiting" }
export type Talk = { read number: string, read name: string, read draft: string, read messages: { Message } }
export type Entry = { read key: number, read talk: Talk }

local talks = {}

local EMPTY: Talk = table.freeze({ number = "", name = "", draft = "", messages = {} :: { Message } })

local stored = slots("talk", EMPTY)

talks.get = stored.get
talks.remove = stored.remove

local function change(key: number, changes: { [string]: any })
	local changed: any = table.clone(stored.get(key))
	for name, value in changes do
		changed[name] = value
	end
	stored.set(key, table.freeze(changed))
end

function talks.with(number: string, name: string): number
	local wanted = numbers.key(number)
	for _, key in stored.keys() do
		if numbers.key(stored.get(key).number) == wanted then
			if name ~= "" then
				change(key, { name = name })
			end
			return key
		end
	end
	return stored.add(table.freeze({ number = numbers.clean(number), name = name, draft = "", messages = {} }))
end

function talks.write(key: number, draft: string)
	change(key, { draft = draft })
end

function talks.send(key: number)
	local talk = stored.get(key)
	local text = string.match(talk.draft, "^%s*(.-)%s*$") or ""
	if text == "" then
		return
	end
	local longer = table.clone(talk.messages)
	table.insert(longer, table.freeze({ text = text, at = ui.now(), state = "waiting" :: "waiting" }))
	change(key, { draft = "", messages = table.freeze(longer) })
end

function talks.forget(key: number, index: number)
	local shorter = table.clone(stored.get(key).messages)
	table.remove(shorter, index)
	change(key, { messages = table.freeze(shorter) })
end

function talks.shownName(talk: Talk): string
	return if talk.name ~= "" then talk.name else numbers.show(talk.number)
end

function talks.latest(): { Entry }
	local found: { Entry } = {}
	for _, key in stored.keys() do
		table.insert(found, { key = key, talk = stored.get(key) })
	end
	table.sort(found, function(left: Entry, right: Entry): boolean
		local before, after = left.talk.messages[#left.talk.messages], right.talk.messages[#right.talk.messages]
		if before and after then
			local gap = ui.between(after.at, before.at)
			return if gap == 0 then left.key > right.key else gap > 0
		elseif before or after then
			return after ~= nil
		end
		return left.key > right.key
	end)
	return found
end

function talks.clean()
	for _, key in table.clone(stored.keys()) do
		local talk = stored.get(key)
		if #talk.messages == 0 and string.match(talk.draft, "%S") == nil then
			stored.remove(key)
		end
	end
end

return table.freeze(talks)
