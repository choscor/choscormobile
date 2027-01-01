--!strict

export type Size = { read used: number, read room: number, read parts: number, read isPlain: boolean }

local BASIC = "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?"
	.. "¡ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜ§¿abcdefghijklmnopqrstuvwxyzäöñüà"
local EXTENDED = "\f^{}\\[~]|€"
local PLAIN_ROOM, PLAIN_PART = 160, 153
local WIDE_ROOM, WIDE_PART = 70, 67

local cost: { [number]: number } = {}
for _, code in utf8.codes(BASIC) do
	cost[code] = 1
end
for _, code in utf8.codes(EXTENDED) do
	cost[code] = 2
end

local function partsOf(costs: { number }, room: number): number
	local parts, used = 1, 0
	for _, size in costs do
		if used + size > room then
			parts, used = parts + 1, 0
		end
		used += size
	end
	return parts
end

return function(text: string): Size
	local plain: { number }, wide: { number } = {}, {}
	local plainUsed, wideUsed = 0, 0
	local isPlain = true
	for _, code in utf8.codes(text) do
		local size = cost[code]
		if size then
			table.insert(plain, size)
			plainUsed += size
		else
			isPlain = false
		end
		local units = if code >= 0x10000 then 2 else 1
		table.insert(wide, units)
		wideUsed += units
	end
	local used = if isPlain then plainUsed else wideUsed
	local single = if isPlain then PLAIN_ROOM else WIDE_ROOM
	if used <= single then
		return { used = used, room = single, parts = 1, isPlain = isPlain }
	end
	local room = if isPlain then PLAIN_PART else WIDE_PART
	local parts = partsOf(if isPlain then plain else wide, room)
	return { used = used, room = parts * room, parts = parts, isPlain = isPlain }
end
