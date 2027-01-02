--!strict
local photo = require("./photo")
local ui = require("@choscormobile/ui")

local WIDTH, HEIGHT = 4000, 3000
local SUNSET = {
	{ brightness = 90, blue = 170, red = 120 },
	{ brightness = 190, blue = 60, red = 170 },
	{ brightness = 60, blue = 140, red = 110 },
}

return function()
	local saved = ui.state("Not saved")
	local chosen = ui.state(nil :: string?)

	local function save()
		saved.value = if ui.phone.saveFile("Sunset.jpg", photo(WIDTH, HEIGHT, SUNSET)) then "Saved" else "Not saved"
	end

	local function choose()
		local found = ui.phone.pickPhotos(1)[1]
		if chosen.value then
			ui.phone.forgetPicture(chosen.value)
		end
		chosen.value = found
	end

	return function()
		local shown = chosen.value
		return ui.Column({
			ui.Stack({ if shown then ui.Picture(shown, { fit = "inside" }) else ui.Text("No photo") })
				:width(320)
				:height(240)
				:background("surface"),
			ui.Text(saved.value),
			ui.Button("Save a sunset", save),
			ui.Button("Choose a photo", choose),
		})
			:gap(24)
			:frame({ maxWidth = math.huge, maxHeight = math.huge })
	end
end
