--!strict

local env = require("@choscormobile/env")

local VIETNAMESE: { [string]: string } = {
	Brightness = "Độ sáng",
	Chart = "Biểu đồ",
	Color = "Màu",
	Divider = "Thanh chia",
	Done = "Xong",
	["Double tap to drop here"] = "Chạm hai lần để thả vào đây",
	["Double tap to pick up"] = "Chạm hai lần để nhấc lên",
	Edit = "Sửa",
	["Picked up. Choose where to drop it."] = "Đã nhấc lên. Hãy chọn nơi thả.",
	Next = "Tiếp theo",
	Previous = "Trước đó",
	Remove = "Xóa",
	Strength = "Độ đậm",
	day = "ngày",
	hour = "giờ",
	minute = "phút",
	month = "tháng",
	now = "bây giờ",
	year = "năm",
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
