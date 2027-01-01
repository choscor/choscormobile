--!strict
local lengths = require("./lengths")
local look = require("./shared/look")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

local PRESETS = { 1, 3, 5, 10, 15, 20, 30, 45, 60 }
local LONGEST = 24 * 60

return function()
	local minutes = ui.saved("timer minutes", 5)
	local ends = ui.saved("timer ends", 0)
	local left = ui.saved("timer left", 0)
	local rang = ui.state(false)

	local function remaining(): number
		return if ends.value > 0 then math.max(ends.value - ui.clock(), 0) else left.value
	end

	local function stop()
		ends.value, left.value = 0, 0
		ui.phone.setAlarm()
	end

	local function start(seconds: number)
		ends.value, left.value = ui.clock() + seconds, 0
		ui.phone.setAlarm(seconds)
	end

	local function pause()
		local rest = remaining()
		ends.value, left.value = 0, rest
		ui.phone.setAlarm()
	end

	local function watch()
		while ends.value > 0 do
			local rest = remaining()
			if rest <= 0 then
				stop()
				rang.value = true
				ui.buzz("warning")
				return
			end
			ui.wait(rest)
		end
	end

	local function time(): ui.View
		return ui.Text(lengths.show(math.ceil(remaining()))):font(64):weight("light"):evenDigits():lineLimit(1):shrinkText(0.5)
	end

	local function ring(): ui.View
		local size = math.min(ui.env.width - 96, ui.env.height * 0.4)
		local share = math.clamp(remaining() / (minutes.value * 60), 0, 1)
		return ui.Stack({
			ui.Circle():stroke("surface", 12),
			ui.Circle():trim(0, share):stroke("accent", { width = 12, cap = "round" }),
			time():padding(28),
		})
			:width(size)
			:height(size)
	end

	local function running(): ui.View
		local isRunning = ends.value > 0
		return ui.Column({
			ui.Stack({ if isRunning and ui.env.phase == "active" then ui.Timeline(1, ring) else ring() })
				:frame({ maxWidth = math.huge, maxHeight = math.huge }),
			ui.Row({
				ui.Button(say({ en = "Cancel", vi = "Hủy" }), stop):style(look.Soft),
				if isRunning
					then ui.Button(say({ en = "Pause", vi = "Tạm dừng" }), pause):style(look.Filled)
					else ui.Button(say({ en = "Go on", vi = "Tiếp tục" }), function()
						start(left.value)
					end):style(look.Filled),
			}):gap(12),
		}):padding(16)
	end

	local function choosing(): ui.View
		local presets: { ui.Child } = {}
		for index, preset in PRESETS do
			presets[index] = ui.Button(say({ en = `{preset} min`, vi = `{preset} phút` }), function()
				minutes.value = preset
			end):style(look.Soft)
		end
		local function step(by: number)
			return function()
				minutes.value = math.clamp(minutes.value + by, 1, LONGEST)
			end
		end
		return ui.Column({
			ui.Row({
				ui.Button(ui.Icon("remove"):font(26):padding(14), step(-1)):disabled(minutes.value <= 1):repeats()
					:describe({ label = say({ en = "One minute less", vi = "Bớt một phút" }) }),
				ui.Text(lengths.show(minutes.value * 60))
					:font(64)
					:weight("light")
					:evenDigits()
					:lineLimit(1)
					:shrinkText(0.5)
					:frame({ maxWidth = math.huge }),
				ui.Button(ui.Icon("add"):font(26):padding(14), step(1)):disabled(minutes.value >= LONGEST):repeats()
					:describe({ label = say({ en = "One minute more", vi = "Thêm một phút" }) }),
			}):frame({ maxWidth = math.huge, maxHeight = math.huge }),
			ui.Grid(3, presets):gap(10),
			ui.Button(say({ en = "Start", vi = "Bắt đầu" }), function()
				start(minutes.value * 60)
			end):style(look.Filled),
		})
			:gap(20)
			:padding(16)
	end

	return {
		ends = ends,
		status = function(): string?
			if ends.value > 0 then
				return say({ en = "until", vi = "đến" }) .. ` {lengths.at(ends.value)}`
			elseif left.value > 0 then
				return say({ en = "paused", vi = "tạm dừng" }) .. ` {lengths.show(math.ceil(left.value))}`
			end
			return nil
		end,
		rang = rang,
		watch = watch,
		view = function(): ui.View
			return ui.Screen(say({ en = "Timer", vi = "Hẹn giờ" }), {
				if ends.value > 0 or left.value > 0 then running() else choosing(),
			})
		end,
	}
end
