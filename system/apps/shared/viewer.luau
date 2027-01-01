--!strict
local pictures = require("./pictures")
local say = require("./words")
local ui = require("@choscormobile/ui")

local LARGEST_ZOOM = 5
local TAPPED_ZOOM = 2.5
local TURNS_AFTER = 60

local NOWHERE = table.freeze({ x = 0, y = 0 })

return ui.component(function(props: {
	whole: ui.State<pictures.Shown>,
	label: string,
	turn: ((by: number) -> ())?,
})
	local zoom = ui.state(1)
	local before = 1
	local place = ui.state(NOWHERE)
	local start = NOWHERE

	local function settle()
		before = zoom.value
		start = place.value
	end

	local function reset()
		zoom.value = 1
		place.value = NOWHERE
		settle()
	end

	return function()
		local shown = props.whole.value
		if shown.state == "loading" then
			return ui.Progress():frame({ maxWidth = math.huge, maxHeight = math.huge })
		elseif shown.state == "failed" then
			return ui.Notice(say({ en = "Can't show this picture", vi = "Không hiển thị được ảnh này" }), {
				icon = "picture",
				message = say({ en = "It is damaged, too large or of an unknown kind.", vi = "Ảnh bị hỏng, quá lớn hoặc không rõ định dạng." }),
			}):frame({ maxWidth = math.huge, maxHeight = math.huge })
		end
		return ui.Stack({
			ui.Picture(shown.name, { fit = "inside" })
				:frame({ maxWidth = math.huge, maxHeight = math.huge })
				:scale(zoom.value)
				:offset(place.value.x, place.value.y),
		})
			:frame({ maxWidth = math.huge, maxHeight = math.huge })
			:clip()
			:onTap(function()
				local isNear = zoom.value > 1
				reset()
				if not isNear then
					zoom.value = TAPPED_ZOOM
					settle()
				end
			end, 2)
			:onPinch(function(pinch, ended)
				zoom.value = math.clamp(before * pinch.scale, 1, LARGEST_ZOOM)
				if ended then
					if zoom.value == 1 then
						reset()
					end
					settle()
				end
			end)
			:onDrag(function(drag, ended)
				if zoom.value > 1 then
					local wide, high = drag.size.width * (zoom.value - 1) / 2, drag.size.height * (zoom.value - 1) / 2
					place.value = table.freeze({
						x = math.clamp(start.x + drag.moved.x, -wide, wide),
						y = math.clamp(start.y + drag.moved.y, -high, high),
					})
					if ended then
						settle()
					end
				elseif props.turn and ended and not drag.cancelled and math.abs(drag.moved.x) > TURNS_AFTER then
					props.turn(if drag.moved.x < 0 then 1 else -1)
				end
			end)
			:onChange(shown.name, reset)
			:describe({ label = props.label, role = "picture" })
	end
end)
