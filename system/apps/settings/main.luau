--!strict
local internet = require("./internet")
local look = require("./shared/look")
local say = require("./shared/words")
local storage = require("./storage")
local ui = require("@choscormobile/ui")
local update = require("./update")

type Name =
	"language"
	| "colors"
	| "textSize"
	| "boldText"
	| "moreContrast"
	| "reduceMotion"
	| "reduceTransparency"
	| "screenOffAfter"

local TINT: ui.Color = { light = "#4B5563", dark = "#AEB9C7" }

local function length(seconds: number): string
	return if seconds < 60
		then `{seconds} s`
		else say({ en = `{seconds // 60} min`, vi = `{seconds // 60} phút` })
end

return function()
	local now: ui.State<any> = ui.state(false)
	local isRefused = ui.state(false)
	local asking = ui.state(false)
	local space: ui.State<any> = ui.state(false)
	local path = ui.list({} :: { string })

	local function refresh()
		local found = ui.settings.read()
		now.value = if found then table.freeze(found) else false
		isRefused.value = found == nil
		space.value = ui.settings.storage() or false
	end

	local function allowInternet(id: number, isAllowed: boolean)
		ui.task(function()
			ui.settings.allowInternet(id, isAllowed)
			space.value = ui.settings.storage() or false
		end)
	end

	local function setting(name: Name): any
		return ui.part(function(): any
			return now.value[name]
		end, function(value: any)
			local changed: any = table.clone(now.value)
			changed[name] = value
			now.value = table.freeze(changed)
			ui.task(function()
				if not ui.settings.change({ [name] = value }) then
					refresh()
				end
			end)
		end)
	end

	local function choices(values: { number }, label: (number) -> string): { { label: string, value: number } }
		local all = {}
		for index, value in values do
			all[index] = { label = label(value), value = value }
		end
		return all
	end

	local function link(label: string, page: string): ui.View
		return ui.Button(
			ui.Row({
				ui.Text(label):color("text"),
				ui.Spacer(),
				ui.Icon("forward"):font(16):color("tertiary"),
			}),
			function()
				ui.task(function()
					space.value = ui.settings.storage() or false
				end)
				path:set({ page })
			end
		):style(look.Line)
	end

	local function form(): ui.View
		return ui.Form({
			ui.Section({}, {
				link("Internet", "internet"),
				if space.value and space.value.system and space.value.system.updates
					then link(say({ en = "System update", vi = "Cập nhật hệ thống" }), "update")
					else false,
			}):style(look.Rows),
			ui.Section({
				footer = say({
					en = "Automatic is dark in the evening and at night.",
					vi = "Tự động là tối vào buổi tối và ban đêm.",
				}),
			}, {
				ui.Picker(say({ en = "Language", vi = "Ngôn ngữ" }), setting("language"), {
					{ label = "English", value = "en" },
					{ label = "Tiếng Việt", value = "vi" },
				}),
				ui.Picker(say({ en = "Colors", vi = "Màu sắc" }), setting("colors"), {
					{ label = say({ en = "Light", vi = "Sáng" }), value = "light" },
					{ label = say({ en = "Dark", vi = "Tối" }), value = "dark" },
					{ label = say({ en = "Automatic", vi = "Tự động" }), value = "automatic" },
				}),
			}),
			ui.Section({ title = say({ en = "Reading", vi = "Hiển thị" }) }, {
				ui.Picker(
					say({ en = "Text size", vi = "Cỡ chữ" }),
					setting("textSize"),
					choices(ui.settings.textSizes, function(percent)
						return `{percent}%`
					end)
				),
				ui.Toggle(say({ en = "Bold text", vi = "Chữ đậm" }), setting("boldText")),
				ui.Toggle(say({ en = "More contrast", vi = "Tăng tương phản" }), setting("moreContrast")),
				ui.Toggle(say({ en = "Less motion", vi = "Giảm chuyển động" }), setting("reduceMotion")),
				ui.Toggle(say({ en = "Less transparency", vi = "Giảm trong suốt" }), setting("reduceTransparency")),
			}),
			ui.Section({}, {
				ui.Picker(
					say({ en = "Screen off after", vi = "Tắt màn hình sau" }),
					setting("screenOffAfter"),
					choices(ui.settings.screenTimes, length)
				),
			}),
			ui.Section({}, {
				link(say({ en = "Apps and storage", vi = "Ứng dụng và bộ nhớ" }), "storage"),
			}):style(look.Rows),
			ui.Section({
				footer = say({
					en = "The phone locks and asks for your passcode first. Settings never sees it.",
					vi = "Điện thoại sẽ khóa và hỏi mật mã hiện tại trước. Ứng dụng Cài đặt không thấy mật mã.",
				}),
			}, {
				ui.Button(say({ en = "Change passcode", vi = "Đổi mật mã" }), function()
					asking.value = true
				end):style(look.Line),
			}):style(look.Rows),
		})
	end

	local function home(): ui.View
		return ui.Screen(say({ en = "Settings", vi = "Cài đặt" }), {
			if now.value
				then form()
				elseif isRefused.value
				then ui.Notice(say({ en = "Settings can't be read", vi = "Không đọc được cài đặt" }), { icon = "settings" })
				else ui.Spacer(),
		})
	end

	local function details(page: string): ui.View
		if page == "internet" then
			return ui.Screen("Internet", {
				if space.value
					then internet(space.value.addresses)
					else ui.Notice(
						say({ en = "The network can't be read", vi = "Không đọc được mạng" }),
						{ icon = "settings" }
					),
			})
		end
		if page == "update" then
			return ui.Screen(say({ en = "System update", vi = "Cập nhật hệ thống" }), {
				if space.value and space.value.system then update(space.value.system) else ui.Spacer(),
			})
		end
		return ui.Screen(say({ en = "Apps and storage", vi = "Ứng dụng và bộ nhớ" }), {
			if space.value
				then storage(space.value, allowInternet)
				else ui.Notice(say({ en = "Storage can't be read", vi = "Không đọc được bộ nhớ" }), { icon = "settings" }),
		})
	end

	return function()
		return look.app(
			ui.Navigation(path, home, details)
				:task(function()
					if ui.env.phase == "active" then
						refresh()
					end
				end, ui.env.phase)
				:choices(asking, {
					title = say({ en = "Change your passcode?", vi = "Đổi mật mã?" }),
					actions = {
						{
							label = say({ en = "Lock and change", vi = "Khóa và đổi" }),
							run = function()
								ui.settings.changePasscode()
							end,
						},
					},
				}),
			TINT
		)
	end
end
