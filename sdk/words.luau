--!strict

local env = require("@choscormobile/env")

local VIETNAMESE: { [string]: string } = {
	Back = "Quay lại",
	Cancel = "Hủy",
	Clear = "Xóa",
	["Earlier month"] = "Tháng trước",
	["Later month"] = "Tháng sau",
	Less = "Bớt",
	More = "Thêm",
	OK = "OK",
	Search = "Tìm kiếm",
	Slider = "Thanh trượt",
}

return function(english: string): string
	return if env.values.locale == "vi" then VIETNAMESE[english] or english else english
end
