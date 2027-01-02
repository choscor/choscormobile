--!strict
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

local function internet(addresses: ui.Addresses): ui.View
	local isConnected = addresses.v4 ~= nil or addresses.v6 ~= nil
	local none = say({ en = "None", vi = "Không có" })
	return ui.Form({
		ui.Section({
			footer = say({
				en = "An app uses the internet only after you allow it. You can change that in Apps and storage.",
				vi = "Ứng dụng chỉ dùng internet sau khi bạn cho phép. Bạn có thể đổi trong Ứng dụng và bộ nhớ.",
			}),
		}, {
			ui.Value(
				say({ en = "Status", vi = "Trạng thái" }),
				if isConnected
					then say({ en = "Connected", vi = "Đã kết nối" })
					else say({ en = "Not connected", vi = "Chưa kết nối" })
			),
			ui.Value(say({ en = "IPv4 address", vi = "Địa chỉ IPv4" }), addresses.v4 or none),
			ui.Value(say({ en = "IPv6 address", vi = "Địa chỉ IPv6" }), addresses.v6 or none),
		}),
	})
end

return internet
