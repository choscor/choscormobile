--!strict
export type Color = { brightness: number, blue: number, red: number }

local BLOCK = 16
local MIDDLE = 128
local ONES = string.rep("\1", 64)
local NO_CODES = string.rep("\0", 15)

local function section(kind: number, contents: string): string
	return string.pack(">BBI2", 0xFF, kind, #contents + 2) .. contents
end

local function header(width: number, height: number): string
	return table.concat({
		"\xFF\xD8",
		section(0xDB, "\0\8" .. string.sub(ONES, 2)),
		section(0xC0, string.pack(">BI2I2B", 8, height, width, 3) .. "\1\x22\0\2\x11\0\3\x11\0"),
		section(0xC4, "\0\1\0\0\0\8" .. string.rep("\0", 11) .. "\0\1\2\3\4\5\6\7\8"),
		section(0xC4, "\x10\1" .. NO_CODES .. "\0"),
		section(0xDA, "\3\1\0\2\0\3\0\0\63\0"),
	})
end

return function(width: number, height: number, bands: { Color }): string
	local parts = { header(width, height) }
	local held, heldBits = 0, 0

	local function write(value: number, bits: number)
		for place = bits - 1, 0, -1 do
			held = held * 2 + bit32.extract(value, place)
			heldBits += 1
			if heldBits == 8 then
				table.insert(parts, if held == 0xFF then "\xFF\0" else string.char(held))
				held, heldBits = 0, 0
			end
		end
	end

	local function writeZeros(count: number)
		local first = math.min(count, (8 - heldBits) % 8)
		write(0, first)
		local bytes = (count - first) // 8
		table.insert(parts, string.rep("\0", bytes))
		write(0, count - first - bytes * 8)
	end

	local function writeBlock(change: number)
		if change == 0 then
			write(0, 2)
			return
		end
		local size = 32 - bit32.countlz(math.abs(change))
		write(15 + size, 5)
		write(if change > 0 then change else change + bit32.lshift(1, size) - 1, size)
		write(0, 1)
	end

	local across, down = math.ceil(width / BLOCK), math.ceil(height / BLOCK)
	local before: Color = { brightness = MIDDLE, blue = MIDDLE, red = MIDDLE }
	for index, band in bands do
		local rows = down * index // #bands - down * (index - 1) // #bands
		writeBlock(band.brightness - before.brightness)
		writeZeros(3 * 2)
		writeBlock(band.blue - before.blue)
		writeBlock(band.red - before.red)
		writeZeros((rows * across - 1) * 6 * 2)
		before = band
	end
	write(0x7F, (8 - heldBits) % 8)
	table.insert(parts, "\xFF\xD9")
	return table.concat(parts)
end
