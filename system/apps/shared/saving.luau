--!strict
local look = require("./look")
local say = require("./words")
local ui = require("@choscormobile/ui")

return function(name: string, title: string, icon: string): ui.View
	return ui.Screen(title, {
		ui.Column({
			ui.Spacer(),
			ui.Stack({ ui.Icon(icon):font(40):color("accent") }):width(96):height(96):background("surface"):corner(48),
			ui.Text(name):font("heading"):lineLimit(3):truncate("middle"):textAlign("center"),
			ui.Text(say({ en = "Another app wants to save this.", vi = "Một ứng dụng khác muốn lưu tệp này." }))
				:color("secondary")
				:textAlign("center"),
			ui.Spacer(),
			ui.Button(say({ en = "Save", vi = "Lưu" }), function()
				ui.phone.finishSaving(true)
			end):style(look.Filled),
			ui.Button(say({ en = "Don't save", vi = "Không lưu" }), function()
				ui.phone.finishSaving(false)
			end):style(look.Soft),
		})
			:gap(14)
			:padding(20)
			:frame({ maxWidth = math.huge, maxHeight = math.huge }),
	})
end
