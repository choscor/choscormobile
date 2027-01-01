--!strict
local ui = require("@choscormobile/ui")

local SKY: { ui.Color } = { { hex = "#4FA3FF" }, { hex = "#B45CFF" }, { hex = "#FF6B8B" } }

local function heart(pen: ui.Pen)
	pen:move(50, 90):curve(0, 50, 10, 10, 50, 30):curve(90, 10, 100, 50, 50, 90):close()
end

local function card(view: ui.View)
	return view:frame({ maxWidth = math.huge, minHeight = 96 })
end

return function()
	local progress = ui.state(0.25)
	local turned = ui.state(false)

	return function()
		return ui.Screen("Shapes", {
			ui.Scroll("vertical", { ui.Column {
				ui.Grid({ min = 96 }, {
					card(ui.Rectangle():fill(ui.linearGradient(SKY, "topLeading", "bottomTrailing")):corner(16)),
					card(ui.Circle():fill(ui.radialGradient({ "white", "accent" }, 48))),
					card(ui.Ellipse():fill(ui.angularGradient({ "danger", "warning", "success", "danger" }))),
					card(ui.Capsule():stroke("danger", 6)),
					card(ui.Path({ width = 100, height = 100 }, heart):fill("danger")),
					card(ui.Path({ width = 100, height = 100 }, heart):stroke("text", 3):trim(0, 0.5)),
				})
					:gap(16)
					:padding(16),
				ui.Text("Shadow"):padding(24):background("background"):corner(16):shadow(12, { y = 6 }),
				ui.Row {
					ui.Text("Dark"):padding(16):background("background"):theme("dark"),
					ui.Text("Tint"):color("accent"):padding(16)
						:background({ color = "accent", opacity = 0.2 })
						:tint({ hex = "#B45CFF" }),
					ui.Row { ui.Rectangle():fill("accent"), ui.Rectangle():fill("warning") }
						:frame({ width = 64, height = 64 })
						:corner(20)
						:clip(),
				}
					:gap(16),
				ui.Stack {
					ui.Circle():stroke("separator", 10),
					ui.Circle():stroke("accent", 10):trim(0, progress.value):rotation(-90),
					ui.Text(`{math.round(progress.value * 100)}%`),
				}
					:frame({ width = 120, height = 120 })
					:onTap(function() progress.value = (progress.value + 0.25) % 1.25 end),
				ui.Text("Turn me"):font("title"):padding(12):background("surface"):corner(8):border("accent", 2)
					:rotation(if turned.value then 20 else -20)
					:onTap(function()
						ui.animate("bouncy", function() turned.value = not turned.value end)
					end),
			}:gap(24) }),
		})
	end
end
