--!strict
local fold = require("./shared/fold")
local numbers = require("./shared/numbers")
local slots = require("./shared/slots")

export type Kind = "mobile" | "home" | "work"
export type Number = { read kind: Kind, read number: string }
export type Person = {
	read name: string,
	read numbers: { Number },
	read email: string,
	read company: string,
	read note: string,
	read favorite: boolean,
}
export type Entry = { read key: number, read person: Person, read sorting: string }

local people = {}

people.empty = table.freeze({
	name = "",
	numbers = {} :: { Number },
	email = "",
	company = "",
	note = "",
	favorite = false,
}) :: Person

local stored = slots("person", people.empty)

people.get = stored.get
people.remove = stored.remove

local function trim(text: string): string
	return string.match(text, "^%s*(.-)%s*$") or ""
end

local function tidy(person: Person): Person
	local kept: { Number } = {}
	for _, entry in person.numbers do
		if trim(entry.number) ~= "" then
			table.insert(kept, table.freeze({ kind = entry.kind, number = trim(entry.number) }))
		end
	end
	return table.freeze({
		name = trim(person.name),
		numbers = table.freeze(kept),
		email = trim(person.email),
		company = trim(person.company),
		note = trim(person.note),
		favorite = person.favorite,
	})
end

function people.shownName(person: Person): string
	if person.name ~= "" then
		return person.name
	elseif person.company ~= "" then
		return person.company
	end
	local first = person.numbers[1]
	return if first then numbers.show(first.number) else person.email
end

function people.isEmpty(person: Person): boolean
	return people.shownName(tidy(person)) == ""
end

function people.save(key: number?, person: Person): number
	local tidied = tidy(person)
	if key then
		stored.set(key, tidied)
		return key
	end
	return stored.add(tidied)
end

local function matches(person: Person, wanted: string, digits: string): boolean
	if string.find(fold(`{person.name}\n{person.company}\n{person.email}`), wanted, 1, true) then
		return true
	end
	if digits ~= "" then
		for _, entry in person.numbers do
			if string.find(numbers.key(entry.number), digits, 1, true) then
				return true
			end
		end
	end
	return false
end

function people.find(words: string): { Entry }
	local wanted = fold(trim(words))
	local digits = if numbers.clean(words) ~= "" then numbers.key(words) else ""
	local found: { Entry } = {}
	for _, key in stored.keys() do
		local person = stored.get(key)
		if matches(person, wanted, digits) then
			table.insert(found, { key = key, person = person, sorting = fold(people.shownName(person)) })
		end
	end
	table.sort(found, function(left: Entry, right: Entry): boolean
		if left.person.favorite ~= right.person.favorite then
			return left.person.favorite
		elseif left.sorting ~= right.sorting then
			return left.sorting < right.sorting
		end
		return left.key < right.key
	end)
	return found
end

function people.count(): number
	return #stored.keys()
end

return table.freeze(people)
