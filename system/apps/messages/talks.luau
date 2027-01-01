--!strict
local numbers = require("./shared/numbers")
local slots = require("./shared/slots")
local ui = require("@choscormobile/ui")

export type State = ui.TextState | "kept" | "arrived"
export type Message = {
	read text: string,
	read at: ui.Date,
	read state: State,
	read sent: number?,
	read key: number?,
}
export type Talk = { read number: string, read name: string, read draft: string, read isNew: boolean?, read messages: { Message } }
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

local function identity(number: string): string
	return if numbers.isComplete(number) then numbers.key(number) else number
end

function talks.with(number: string, name: string): number
	local wanted = identity(number)
	for _, key in stored.keys() do
		if identity(stored.get(key).number) == wanted then
			if name ~= "" then
				change(key, { name = name })
			end
			return key
		end
	end
	local written = if numbers.isComplete(number) then numbers.clean(number) else number
	return stored.add(table.freeze({ number = written, name = name, draft = "", messages = {} }))
end

local function mark(key: number, place: number, state: State, sent: number)
	local messages = table.clone(stored.get(key).messages)
	local changed: any = table.clone(messages[place])
	changed.state = state
	changed.sent = sent
	messages[place] = table.freeze(changed)
	change(key, { messages = table.freeze(messages) })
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
	local message: Message = table.freeze({ text = text, at = ui.now(), state = "kept" :: State })
	local longer = table.clone(talk.messages)
	table.insert(longer, message)
	change(key, { draft = "", messages = table.freeze(longer) })
	local sent = ui.texts.send(talk.number, text)
	local place = table.find(stored.get(key).messages, message)
	if sent and place then
		mark(key, place, "waiting", sent)
	end
end

function talks.receive(text: ui.ArrivedText, isOpen: (number) -> boolean)
	local key = talks.with(text.from, "")
	local longer = table.clone(stored.get(key).messages)
	for _, message in longer do
		if message.key == text.key then
			return
		end
	end
	local words = if text.isWhole then text.text else `{text.text} […]`
	table.insert(longer, table.freeze({ text = words, at = text.at, state = "arrived" :: State, key = text.key }))
	change(key, { isNew = not isOpen(key), messages = table.freeze(longer) })
end

function talks.refresh()
	for _, key in table.clone(stored.keys()) do
		for place, message in stored.get(key).messages do
			local sent = message.sent
			if sent and (message.state == "waiting" or message.state == "sent") then
				local state = ui.texts.state(sent)
				if state and state ~= message.state and stored.get(key).messages[place] == message then
					mark(key, place, state, sent)
				end
			end
		end
	end
end

function talks.read(key: number)
	if stored.get(key).isNew then
		change(key, { isNew = false })
	end
end

function talks.canReply(talk: Talk): boolean
	return numbers.isComplete(talk.number)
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
