--!strict
local look = require("./shared/look")
local say = require("./shared/words")
local size = require("./shared/size")
local ui = require("@choscormobile/ui")

local ICON = 40

local function nameOf(app: ui.StoredApp): string
	return if app.vietnamese == "" then app.name else say({ en = app.name, vi = app.vietnamese })
end

local function row(app: ui.StoredApp): ui.View
	return look.row(ui.Row({
		ui.Stack({ ui.Icon(app.icon):font(ICON * 0.5):color("white") })
			:width(ICON)
			:height(ICON)
			:background({ hex = app.color })
			:corner(ICON * 0.3)
			:describe({ hidden = true } :: any),
		ui.Column({
			ui.Text(nameOf(app)):lineLimit(1),
			ui.Text(size(app.size)):font("footnote"):color("secondary"),
		})
			:align("leading")
			:gap(2)
			:frame({ maxWidth = math.huge, align = "leading" }),
		if app.canRemove
			then ui.Button(ui.Text(say({ en = "Remove", vi = "Gỡ" })):padding({ top = 10, bottom = 10, leading = 12 }), function()
				ui.settings.removeApp(app.id)
			end, { role = "danger" }):describe({ label = say({ en = `Remove {app.name}`, vi = `Gỡ {nameOf(app)}` }) })
			else false,
	}):gap(12))
end

local function storage(found: ui.Storage): ui.View
	local apps = table.clone(found.apps)
	table.sort(apps, function(left: ui.StoredApp, right: ui.StoredApp): boolean
		return if left.size == right.size then left.id < right.id else left.size > right.size
	end)
	local rows: { ui.Child } = {}
	for index, app in apps do
		rows[index] = row(app)
	end
	return ui.Form({
		ui.Section({}, {
			ui.Value(say({ en = "Free", vi = "Còn trống" }), size(found.free)),
			ui.Value(say({ en = "In total", vi = "Tổng cộng" }), size(found.total)),
			ui.Value(say({ en = "System version", vi = "Phiên bản hệ thống" }), found.version),
		}),
		ui.Section({
			title = say({ en = "Apps", vi = "Ứng dụng" }),
			footer = say({
				en = "Apps that came with the phone can't be removed.",
				vi = "Không gỡ được ứng dụng có sẵn trong điện thoại.",
			}),
		}, rows):style(look.Rows),
	})
end

return storage
