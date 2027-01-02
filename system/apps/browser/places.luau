--!strict
local SEARCH = "https://html.duckduckgo.com/html/?q="

local places = {}

local function escaped(words: string): string
	local found = string.gsub(words, "[^%w%-_%.~ ]", function(letter: string): string
		return string.format("%%%02X", string.byte(letter))
	end)
	return (string.gsub(found, " ", "+"))
end

function places.read(typed: string): string?
	local words = string.match(typed, "^%s*(.-)%s*$") or ""
	if words == "" then
		return nil
	elseif string.find(words, "^%a[%w+.-]*://") then
		return words
	elseif string.find(words, "^[^%s/?#]+%.[^%s/?#.%d][^%s/?#.]*[^%s]*$") or string.find(words, "^%d+%.%d+%.%d+%.%d+[:/]?%S*$") then
		return `https://{words}`
	end
	return SEARCH .. escaped(words)
end

function places.host(address: string): string
	local host = string.match(address, "^%a+://([^/?#]+)") or address
	return (string.gsub(host, "^www%.", ""))
end

return places
