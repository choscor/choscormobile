--!strict

local system = {}

local asked: { string } = {}

local function ask(kind: string, text: any)
	if type(text) ~= "string" then
		error(`{kind} needs text, not a {type(text)}`, 3)
	end
	table.insert(asked, string.pack("<s4s4", kind, text))
end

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

function system.take(): string
	local taken = table.concat(asked)
	table.clear(asked)
	return taken
end

return system
