--!strict
local look = require("./shared/look")
local newPictures = require("./shared/pictures")
local saving = require("./shared/saving")
local say = require("./shared/words")
local Viewer = require("./shared/viewer")
local ui = require("@choscormobile/ui")

local TINT: ui.Color = { light = "#7A5BA8", dark = "#C3A9EA" }
local COLUMNS = 3
local GAP = 3

local Tiles = ui.ListStyle(function(parts)
	return ui.Stack({ parts.content }):padding({ bottom = GAP })
end)

local function shownName(name: string): string
	return string.match(name, "^(.+)%.%w+$") or name
end

return function()
	local offered = ui.phone.offeredFile()
	if offered then
		return function()
			return look.app(saving(offered, say({ en = "Save this photo?", vi = "Lưu ảnh này?" }), "picture"), TINT)
		end
	end
	local side = (ui.env.width - GAP * (COLUMNS - 1)) / COLUMNS
	local pictures = newPictures(side, side)
	local names: ui.State<{ string }> = ui.state({})
	local isRead = ui.state(false)
	local path = ui.list({} :: { string })
	local deleting = ui.state(false)
	local isPicking = ui.phone.isPicking()

	local function refresh()
		local files = ui.files.list()
		pictures.knows(files)
		local found: { string } = {}
		for index, file in files do
			found[index] = file.name
		end
		table.sort(found)
		names.value = table.freeze(found)
		isRead.value = true
	end

	local function choose(name: string)
		if isPicking then
			ui.phone.finishPicking({ name = shownName(name), file = name })
		else
			path:set({ name })
		end
	end

	local function tile(name: string): ui.View
		return ui.Stack({ pictures.small(name) })
			:onTap(function()
				choose(name)
			end)
			:describe({ label = shownName(name), role = "button" })
			:id(name)
	end

	local function grid(): ui.View
		local all = names.value
		local rows: { number } = {}
		for first = 1, #all, COLUMNS do
			table.insert(rows, first)
		end
		return ui.List(rows, function(first)
			return all[first]
		end, function(first)
			local tiles: { ui.Child } = {}
			for index = first, math.min(first + COLUMNS - 1, #all) do
				table.insert(tiles, tile(all[index]))
			end
			return ui.Row(tiles):gap(GAP):frame({ maxWidth = math.huge, align = "leading" })
		end):style(Tiles)
	end

	local function home(): ui.View
		local screen = ui.Screen(
			if isPicking then say({ en = "Choose a photo", vi = "Chọn ảnh" }) else say({ en = "Photos", vi = "Ảnh" }),
			{
				if not isRead.value
					then ui.Spacer()
					elseif #names.value == 0 then ui.Notice(say({ en = "No photos yet", vi = "Chưa có ảnh" }), {
						icon = "picture",
						message = say({
							en = "Photos that you save from other apps will appear here.",
							vi = "Ảnh bạn lưu từ ứng dụng khác sẽ xuất hiện ở đây.",
						}),
					})
					else grid(),
			}
		)
		if isPicking then
			screen:toolbar({
				{
					place = "leading",
					view = ui.Button(say({ en = "Cancel", vi = "Hủy" }), function()
						ui.phone.finishPicking()
					end),
				},
			})
		end
		return screen
	end

	local function turn(by: number)
		local place = table.find(names.value, path.items[1])
		local name = place and names.value[place + by]
		if name then
			path:set({ name })
		end
	end

	local function remove()
		local name = path.items[1]
		if ui.files.delete(name) then
			path:set({})
			refresh()
		end
	end

	local function photo(name: string): ui.View
		local viewer = Viewer({ whole = pictures.whole, label = shownName(name), turn = turn })
		return look.onBlack(ui.Screen(shownName(name), { viewer })
			:toolbar({
				{
					view = ui.Button(ui.Icon("delete"):font(22):padding(8), function()
						deleting.value = true
					end):describe({ label = say({ en = "Delete", vi = "Xóa" }) }),
				},
			}))
	end

	return function()
		return look.app(
			ui.Navigation(path, home, photo)
				:task(function()
					if ui.env.phase == "active" then
						refresh()
					end
				end, ui.env.phase)
				:onChange(path.items[1] or "", function(name: string)
					pictures.open(if name == "" then nil else name)
				end)
				:choices(deleting, {
					title = say({ en = "Delete this photo?", vi = "Xóa ảnh này?" }),
					actions = { { label = say({ en = "Delete photo", vi = "Xóa ảnh" }), role = "danger", run = remove } },
				}),
			TINT
		)
	end
end
