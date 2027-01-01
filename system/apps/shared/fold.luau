--!strict

local BASES = {
	a = "àáảãạăằắẳẵặâầấẩẫậ",
	d = "đ",
	e = "èéẻẽẹêềếểễệ",
	i = "ìíỉĩị",
	o = "òóỏõọôồốổỗộơờớởỡợ",
	u = "ùúủũụưừứửữự",
	y = "ỳýỷỹỵ",
}
local CAPITALS = {
	a = "ÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬ",
	d = "Đ",
	e = "ÈÉẺẼẸÊỀẾỂỄỆ",
	i = "ÌÍỈĨỊ",
	o = "ÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢ",
	u = "ÙÚỦŨỤƯỪỨỬỮỰ",
	y = "ỲÝỶỸỴ",
}
local FIRST_MARK, LAST_MARK = 0x300, 0x36F

local plain: { [string]: string } = {}
for _, group in { BASES, CAPITALS } do
	for base, letters in group do
		for letter in string.gmatch(letters, utf8.charpattern) do
			plain[letter] = base
		end
	end
end
for mark = FIRST_MARK, LAST_MARK do
	plain[utf8.char(mark)] = ""
end

local function fold(text: string): string
	return (string.gsub(string.lower(text), "[\xC2-\xF4][\x80-\xBF]*", plain))
end

return fold
