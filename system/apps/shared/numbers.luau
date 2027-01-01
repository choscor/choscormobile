--!strict

local numbers = {}

local COUNTRY = "84"

function numbers.clean(written: string): string
	local digits = string.gsub(written, "[^%d]", "")
	return if string.match(written, "^%s*%+") then `+{digits}` else digits
end

function numbers.key(written: string): string
	local cleaned = numbers.clean(written)
	local abroad = string.match(cleaned, `^%+{COUNTRY}0?(%d+)$`) or string.match(cleaned, `^00{COUNTRY}0?(%d+)$`)
	return if abroad then `0{abroad}` else cleaned
end

function numbers.isComplete(written: string): boolean
	local _, digits = string.gsub(written, "%d", "")
	return digits >= 3 and digits <= 15 and string.match(written, "^%s*%+?[%d%s%.%-%(%)]+$") ~= nil
end

function numbers.show(written: string): string
	local cleaned = numbers.clean(written)
	local first, second, third = string.match(cleaned, "^(0%d%d%d)(%d%d%d)(%d%d%d)$")
	if first then
		return `{first} {second} {third}`
	end
	first, second, third = string.match(cleaned, `^%+{COUNTRY}(%d%d%d)(%d%d%d)(%d%d%d)$`)
	return if first then `+{COUNTRY} {first} {second} {third}` else written
end

return table.freeze(numbers)
