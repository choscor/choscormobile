--!strict

local ui = require("@choscormobile/ui")

local Walk = ui.component(function(props: { size: string, left: number })
	return function()
		local isSmall = props.size == "small"
		return ui.Column({
			ui.Row({ ui.Icon("heart"):color("white"), ui.Spacer(), ui.Text(`{props.left}`):font("title") }),
			ui.Spacer(),
			ui.Text(if props.left == 0 then "All done" else "Next walk"):font("heading"),
			not isSmall and ui.Text("Twenty minutes around the lake"):font("footnote"):opacity(0.8),
		})
			:align("leading")
			:gap(4)
			:padding(16)
			:color("white")
			:frame({ maxWidth = 1000, maxHeight = 1000 })
			:background({ hex = "#3F8F6B" })
	end
end)

return function()
	local left = ui.saved("walks left", 3)
	local outside = ui.saved("outside", false)

	local function toggle()
		if outside.value then
			left.value = math.max(left.value - 1, 0)
		end
		outside.value = not outside.value
	end

	ui.widget("next", {
		title = "Next walk",
		about = "How many walks are left today",
		sizes = { "small", "medium" },
		views = function(size)
			local tomorrow = ui.add(ui.date({ year = ui.now().year, month = ui.now().month, day = ui.now().day }), { days = 1 })
			return {
				{ view = Walk({ size = size, left = left.value }), link = "walk" },
				{ at = tomorrow, view = Walk({ size = size, left = 3 }), link = "walk" },
			}
		end,
	})

	ui.liveCard("outside", {
		title = "Outside now",
		views = function(part)
			if not outside.value then
				return nil
			end
			local line = ui.Row({ ui.Icon("heart"):color("success"), ui.Text("Walking"), ui.Spacer(), ui.Text(`{left.value} left`) })
				:gap(8)
				:padding({ leading = 14, trailing = 14 })
			return if part == "compact" then line:font("footnote") else ui.Column({ line:font("heading") })
		end,
	})

	ui.quickControl("outside", {
		title = "Walk",
		icon = "heart",
		on = function()
			return outside.value
		end,
		run = toggle,
	})

	ui.onLink(function(link)
		if link == "walk" and not outside.value then
			toggle()
		end
	end)

	return function()
		return ui.Column({
			ui.Text(`{left.value}`):font("largeTitle"),
			ui.Text("walks left today"):color("secondary"),
			ui.Button(if outside.value then "Back home" else "Go outside", toggle),
		}):gap(12)
	end
end
