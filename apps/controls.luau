--!strict
local ui = require("@choscormobile/ui")

local sizes = {
	{ label = "Small", value = "small" },
	{ label = "Medium", value = "medium" },
	{ label = "Large", value = "large" },
}

return function()
	local name = ui.state("")
	local wifi = ui.state(true)
	local volume = ui.state(0.4)
	local guests = ui.state(2)
	local size = ui.state("medium")
	local asking = ui.state(false)

	return function()
		return ui.Screen("Controls", {
			ui.Form {
				ui.Section({ title = "Typing" }, {
					ui.TextField("Your name", name),
					ui.Text(`Hello, {if name.value == "" then "stranger" else name.value}`),
				}),
				ui.Section({ title = "Choosing" }, {
					ui.Toggle("Wi-Fi", wifi),
					ui.Slider(volume):disabled(not wifi.value),
					ui.Stepper(`{guests.value} guests`, guests, { min = 1, max = 8 }),
					ui.Picker("Size", size, sizes),
				}),
				ui.Section({ title = "Showing", footer = "Nothing here has a style yet." }, {
					ui.Progress(volume.value),
					ui.Label("Messages", "message"),
					ui.Button("Delete everything", function() asking.value = true end, { role = "danger" }),
				}),
			},
		})
			:alert(asking, {
				title = "Delete everything?",
				message = "This can't be undone.",
				actions = {
					{ label = "Delete", role = "danger", run = function() name.value = "" end },
					{ label = "Cancel", role = "cancel" },
				},
			})
	end
end
