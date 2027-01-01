--!strict
local look = require("./shared/look")
local say = require("./shared/words")
local newStopwatch = require("./stopwatch")
local timer = require("./timer")
local ui = require("@choscormobile/ui")

local TINT: ui.Color = { light = "#2F6F8C", dark = "#7CC4E0" }

local function card(title: string, icon: string, read: () -> string?, ends: (() -> number)?)
	ui.liveCard(icon, {
		title = title,
		views = function(part)
			local text = read()
			if not text then
				return nil
			end
			local shown = ui.Row({
				ui.Icon(icon):color(TINT),
				if part == "expanded" then ui.Text(title):bold() else false,
				ui.Spacer(),
				ui.Text(text):evenDigits(),
			})
				:gap(8)
				:padding(if part == "expanded" then 14 else 8)
			local last = if ends then ends() else 0
			return if last > 0 then { view = shown, ends = last } else shown
		end,
	})
end

local function hand(size: number, length: number, width: number, degrees: number, color: ui.Color): ui.View
	return ui.Stack({
		ui.Column({
			ui.Spacer(),
			ui.Capsule():fill(color):width(width):height(length * size),
			ui.Stack({}):height(size / 2 - width / 2),
		}):height(size),
	})
		:width(size)
		:height(size)
		:rotation(degrees)
end

local function face(now: ui.Date, size: number): ui.View
	local parts: { ui.Child } = { ui.Circle():fill("surface"):width(size):height(size) }
	for hour = 1, 12 do
		local angle = math.rad(hour * 30)
		local reach = size * 0.4
		table.insert(
			parts,
			ui.Text(hour)
				:font(size * 0.075)
				:color(if hour % 3 == 0 then "text" else "secondary")
				:offset(math.sin(angle) * reach, -math.cos(angle) * reach)
		)
	end
	table.insert(parts, hand(size, 0.22, 7, (now.hour % 12 + now.minute / 60) * 30, "text"))
	table.insert(parts, hand(size, 0.33, 5, (now.minute + now.second / 60) * 6, "text"))
	table.insert(parts, hand(size, 0.35, 2, now.second * 6, "accent"))
	table.insert(parts, ui.Circle():fill("accent"):width(12):height(12))
	return ui.Stack(parts):width(size):height(size):describe({
		label = say({ en = "Clock", vi = "Đồng hồ" }),
		value = ui.formatDate(now, "HH:mm"),
		role = "picture",
	})
end

local function today(now: ui.Date): ui.View
	local size = math.min(ui.env.width - 72, ui.env.height * 0.42)
	return ui.Column({
		face(now, size),
		ui.Column({
			ui.Text(ui.formatDate(now, "HH:mm:ss")):font(44):evenDigits(),
			ui.Text(ui.formatDate(now, "dddd, d MMMM yyyy")):color("secondary"),
		}):gap(4),
	})
		:gap(28)
		:frame({ maxWidth = math.huge, maxHeight = math.huge })
end

local function clock(): ui.View
	return ui.Screen(say({ en = "Clock", vi = "Đồng hồ" }), {
		if ui.env.phase == "active" then ui.Timeline(1, today) else today(ui.now()),
	})
end

return function()
	local tab = ui.saved("tab", "clock")
	local stopwatch = newStopwatch()
	local countdown = timer()
	card(say({ en = "Timer", vi = "Hẹn giờ" }), "timer", countdown.status, function() return countdown.ends.value end)
	card(say({ en = "Stopwatch", vi = "Bấm giờ" }), "stopwatch", stopwatch.status)

	return function()
		return look.app(
			ui.Tabs(tab, {
				{ value = "clock", label = say({ en = "Clock", vi = "Đồng hồ" }), icon = "clock", view = clock },
				{
					value = "stopwatch",
					label = say({ en = "Stopwatch", vi = "Bấm giờ" }),
					icon = "stopwatch",
					view = stopwatch.view,
				},
				{ value = "timer", label = say({ en = "Timer", vi = "Hẹn giờ" }), icon = "timer", view = countdown.view },
			})
				:task(countdown.watch, countdown.ends.value)
				:alert(countdown.rang, { title = say({ en = "Time is up", vi = "Hết giờ" }) }),
			TINT
		)
	end
end
