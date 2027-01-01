--!strict
local lengths = require("./lengths")
local look = require("./shared/look")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

type Watch = { read before: number, read since: number | false, read laps: { number } }

local NEW: Watch = table.freeze({ before = 0, since = false :: number | false, laps = {} })
local MOST_LAPS = 200

local function elapsed(watch: Watch): number
	return watch.before + (if watch.since then math.max(ui.clock() - watch.since, 0) else 0)
end

return function()
	local watch: ui.State<Watch> = ui.saved("stopwatch", NEW)

	local function toggle()
		local now = watch.value
		watch.value = table.freeze({
			before = elapsed(now),
			since = (if now.since then false else ui.clock()) :: number | false,
			laps = now.laps,
		})
	end

	local function lap()
		local now = watch.value
		if #now.laps >= MOST_LAPS then
			return
		end
		local laps = table.clone(now.laps)
		table.insert(laps, elapsed(now))
		watch.value = table.freeze({ before = now.before, since = now.since, laps = table.freeze(laps) })
	end

	local function time(): ui.View
		return ui.Text(lengths.exact(elapsed(watch.value))):font(64):weight("light"):evenDigits():lineLimit(1):shrinkText(0.5)
	end

	local function laps(): ui.View
		local rows: { ui.Child } = {}
		local all = watch.value.laps
		for index = #all, 1, -1 do
			local length = all[index] - (all[index - 1] or 0)
			rows[#rows + 1] = ui.Value(say({ en = `Lap {index}`, vi = `Vòng {index}` }), lengths.exact(length)):evenDigits():id(index)
		end
		return if #rows == 0 then ui.Spacer() else ui.Form({ ui.Section({}, rows) }):frame({ maxHeight = math.huge })
	end

	local function view(): ui.View
		local now = watch.value
		local isNew = not now.since and now.before == 0
		return ui.Screen(say({ en = "Stopwatch", vi = "Bấm giờ" }), {
			ui.Stack({ if now.since and ui.env.phase == "active" then ui.Timeline(0.1, time) else time() })
				:height(math.min(200, ui.env.height * 0.28))
				:padding({ leading = 24, trailing = 24 }),
			ui.Row({
				ui.Button(
					if now.since then say({ en = "Lap", vi = "Vòng" }) else say({ en = "Reset", vi = "Đặt lại" }),
					if now.since
						then lap
						else function()
							watch.value = NEW
						end
				)
					:disabled(isNew)
					:style(look.Soft),
				ui.Button(
					if now.since
						then say({ en = "Stop", vi = "Dừng" })
						elseif isNew then say({ en = "Start", vi = "Bắt đầu" })
						else say({ en = "Go on", vi = "Tiếp tục" }),
					toggle
				):style(look.Filled),
			})
				:gap(12)
				:padding({ leading = 16, trailing = 16 }),
			laps(),
		})
	end

	return {
		view = view,
		status = function(): string?
			local now = watch.value
			return if now.since
				then say({ en = "since", vi = "từ" }) .. ` {lengths.at(now.since - now.before)}`
				else nil
		end,
	}
end
