--!strict
local look = require("./shared/look")
local say = require("./shared/words")
local sums = require("./sums")
local ui = require("@choscormobile/ui")

type Sum = sums.Sum
type Done = { sum: string, result: number }
type Key = { shown: string, name: string?, kind: "digit" | "tool" | "sign" | "equals", run: () -> () }

local TINT: ui.Color = { light = "#A8572A", dark = "#F0A36E" }
local MOST_DONE = 50
local SIGNS = { ["+"] = "+", ["-"] = "−", ["*"] = "×", ["/"] = "÷" }
local GAP = 10
local EDGE = 16

local KeyStyle = ui.ButtonStyle(function(button)
	return button.label:scale(if button.pressed then 0.93 else 1):animate("snappy", button.pressed)
end)

local function point(): string
	return say({ en = ".", vi = "," })
end

local function written(text: string): string
	local sign, whole, rest = string.match(text, "^(%-?)(%d+)(.*)$")
	if not sign or not whole or not rest then
		return if text == "-" then "−" else text
	end
	local grouped = ui.formatNumber(tonumber(whole) or 0, { groups = true })
	local decimals = string.gsub(rest, "%.", point())
	return (if sign == "-" then "−" else "") .. grouped .. decimals
end

local function shown(value: number): string
	return written(sums.plain(value))
end

local function steps(sum: Sum): string
	local parts = {}
	for _, step in sum.steps do
		table.insert(parts, `{shown(step.value)} {SIGNS[step.sign]}`)
	end
	return table.concat(parts, " ")
end

return function()
	local sum: ui.State<Sum> = ui.saved("sum", sums.empty)
	local done = ui.saved("done", {} :: { Done })
	local showsDone = ui.state(false)

	local function change(work: (Sum) -> Sum)
		return function()
			sum.value = work(sum.value)
		end
	end

	local function finish()
		local before = sum.value
		local after = sums.equals(before)
		sum.value = after
		if before == after or after.failed or not after.result then
			if after.failed then
				ui.buzz("failure")
			end
			return
		end
		local longer: { Done } = { { sum = `{steps(before)} {written(before.entry)}`, result = after.result } }
		for index, old in done.value do
			if index < MOST_DONE then
				table.insert(longer, old)
			end
		end
		done.value = longer
	end

	local function digit(which: string): Key
		return {
			shown = which,
			kind = "digit",
			run = change(function(now)
				return sums.digit(now, which)
			end),
		}
	end

	local function sign(which: sums.Sign, name: string): Key
		return {
			shown = SIGNS[which],
			name = name,
			kind = "sign",
			run = change(function(now)
				return sums.sign(now, which)
			end),
		}
	end

	local function keys(): { Key }
		return {
			{
				shown = "C",
				name = say({ en = "Clear", vi = "Xóa hết" }),
				kind = "tool",
				run = change(function()
					return sums.empty
				end),
			},
			{ shown = "±", name = say({ en = "Change sign", vi = "Đổi dấu" }), kind = "tool", run = change(sums.negate) },
			{ shown = "%", name = say({ en = "Percent", vi = "Phần trăm" }), kind = "tool", run = change(sums.percent) },
			sign("/", say({ en = "Divide", vi = "Chia" })),
			digit("7"),
			digit("8"),
			digit("9"),
			sign("*", say({ en = "Times", vi = "Nhân" })),
			digit("4"),
			digit("5"),
			digit("6"),
			sign("-", say({ en = "Minus", vi = "Trừ" })),
			digit("1"),
			digit("2"),
			digit("3"),
			sign("+", say({ en = "Plus", vi = "Cộng" })),
			digit("0"),
			{ shown = point(), name = say({ en = "Point", vi = "Phẩy" }), kind = "digit", run = change(sums.point) },
			{ shown = "", name = say({ en = "Erase", vi = "Xóa một số" }), kind = "digit", run = change(sums.erase) },
			{ shown = "=", name = say({ en = "Equals", vi = "Bằng" }), kind = "equals", run = finish },
		}
	end

	local function key(which: Key, width: number, height: number): ui.View
		local isSolid = which.kind == "equals"
		local label = if which.shown == "" then ui.Icon("erase"):font(24) else ui.Text(which.shown):font(if which.kind == "digit" then 26 else 30)
		local face = ui.Stack({ label })
			:width(width)
			:height(height)
			:color(if isSolid then look.onTint elseif which.kind == "digit" then "text" else "accent")
			:background(if isSolid then "accent" else "surface")
			:corner(height / 2)
		return ui.Button(face, which.run):describe({ label = which.name or which.shown })
	end

	local function keypad(): ui.View
		local width = (ui.env.width - 2 * EDGE - 3 * GAP) / 4
		local height = math.min(width * 0.86, (ui.env.height * 0.6 - 4 * GAP) / 5)
		local made: { ui.Child } = {}
		for index, which in keys() do
			made[index] = key(which, width, height):id(index)
		end
		return ui.Grid(4, made):gap(GAP):padding(EDGE):style(KeyStyle)
	end

	local function result(): string
		local now = sum.value
		if now.failed then
			return say({ en = "Can't be worked out", vi = "Không tính được" })
		elseif now.result then
			return shown(now.result)
		end
		return if now.entry == "" then "0" else written(now.entry)
	end

	local function display(): ui.View
		local now = sum.value
		local above = steps(now)
		if now.result or now.failed then
			above ..= ` {written(now.entry)} =`
		end
		return ui.Column({
			ui.Spacer(),
			ui.Text(above):font("heading"):weight("regular"):color("secondary"):lineLimit(2):truncate("start"),
			ui.Text(result()):font(56):lineLimit(1):shrinkText(0.4):evenDigits():selectable(),
		})
			:align("trailing")
			:textAlign("trailing")
			:gap(4)
			:padding({ leading = 24, trailing = 24, bottom = 8 })
			:frame({ maxWidth = math.huge, maxHeight = math.huge, align = "bottomTrailing" })
	end

	local function history(): ui.View
		local rows: { ui.Child } = {}
		for index, old in done.value do
			rows[index] = ui.Button(
				ui.Column({
					ui.Text(old.sum):font("footnote"):color("secondary"):lineLimit(1):truncate("start"),
					ui.Text(shown(old.result)):font("heading"):color("text"),
				})
					:align("trailing")
					:gap(2)
					:frame({ maxWidth = math.huge, align = "trailing" })
					:padding({ top = 8, bottom = 8 }),
				function()
					local now = sum.value
					local base = if now.result or now.failed then sums.empty else now
					sum.value = table.freeze({
						steps = base.steps,
						entry = sums.plain(old.result),
						result = false :: number | false,
						failed = false,
					})
					showsDone.value = false
				end
			):id(index)
		end
		return ui.Column({
			ui.Row({
				ui.Text(say({ en = "Earlier sums", vi = "Phép tính trước" })):font("heading"),
				ui.Spacer(),
				ui.Button(say({ en = "Clear", vi = "Xóa" }), function()
					done.value = {}
					showsDone.value = false
				end, { role = "danger" }),
			}):frame({ maxWidth = math.huge }),
			ui.Scroll("vertical", { ui.Column(rows):frame({ maxWidth = math.huge }) }),
		}):gap(8)
	end

	return function()
		return look.app(
			ui.Column({
				ui.Row({
					ui.Spacer(),
					ui.Button(ui.Icon("clock"):font(22):padding(12), function()
						showsDone.value = true
					end)
						:disabled(#done.value == 0)
						:describe({ label = say({ en = "Earlier sums", vi = "Phép tính trước" }) }),
				}):padding({ leading = EDGE, trailing = 8 }),
				display(),
				keypad(),
			})
				:frame({ maxWidth = math.huge, maxHeight = math.huge })
				:sheet(showsDone, history, { sizes = { "medium", "large" } }),
			TINT
		)
	end
end
