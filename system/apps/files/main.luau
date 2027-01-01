--!strict
local look = require("./shared/look")
local fold = require("./shared/fold")
local newPictures = require("./shared/pictures")
local saving = require("./shared/saving")
local say = require("./shared/words")
local Viewer = require("./shared/viewer")
local ui = require("@choscormobile/ui")

type Opened = { read state: "loading" | "text" | "picture" | "unknown", read text: string }

local TINT: ui.Color = { light = "#5C6670", dark = "#B4BFCA" }
local LARGEST_TEXT = 64 * 1024
local LOADING: Opened = table.freeze({ state = "loading" :: "loading", text = "" })
local PICTURE: Opened = table.freeze({ state = "picture" :: "picture", text = "" })
local UNKNOWN: Opened = table.freeze({ state = "unknown" :: "unknown", text = "" })
local PICTURES = { png = true, jpg = true, jpeg = true }

local function isPicture(name: string): boolean
	local ending = string.match(string.lower(name), "%.(%w+)$")
	return ending ~= nil and (PICTURES :: any)[ending] == true
end

local function size(bytes: number): string
	if bytes < 1024 then
		return `{bytes} B`
	elseif bytes < 1024 * 1024 then
		return `{math.ceil(bytes / 1024)} KB`
	end
	local tenths = string.format("%.1f", bytes / 1024 / 1024)
	return `{if ui.env.locale == "vi" then (string.gsub(tenths, "%.", ",")) else tenths} MB`
end

return function()
	local offered = ui.phone.offeredFile()
	if offered then
		return function()
			return look.app(saving(offered, say({ en = "Save this file?", vi = "Lưu tệp này?" }), "file"), TINT)
		end
	end
	local pictures = newPictures(40, 40)
	local files: ui.State<{ newPictures.File }> = ui.state({})
	local isRead = ui.state(false)
	local words = ui.state("")
	local path = ui.list({} :: { string })
	local opened = ui.state(LOADING)
	local deleting = ui.state(false)
	local isPicking = ui.phone.isPicking()

	local function refresh()
		local found = ui.files.list()
		table.sort(found, function(left: newPictures.File, right: newPictures.File): boolean
			local one, other = fold(left.name), fold(right.name)
			return if one == other then left.name < right.name else one < other
		end)
		pictures.knows(found)
		files.value = table.freeze(found)
		isRead.value = true
	end

	local function bytesOf(name: string): number
		for _, file in files.value do
			if file.name == name then
				return file.bytes
			end
		end
		return 0
	end

	local function read(name: string): Opened
		if isPicture(name) then
			return PICTURE
		elseif bytesOf(name) > LARGEST_TEXT then
			return UNKNOWN
		end
		local text = ui.files.read(name)
		if not text or not utf8.len(text) or string.find(text, "%z") then
			return UNKNOWN
		end
		return table.freeze({ state = "text" :: "text", text = text })
	end

	local function open(name: string)
		opened.value = LOADING
		path:set({ name })
		local found = read(name)
		if path.items[1] == name then
			opened.value = found
		end
	end

	local function row(file: newPictures.File): ui.View
		return look.row(ui.Row({
			if isPicture(file.name)
				then ui.Stack({ pictures.small(file.name) }):corner(8):clip()
				else ui.Stack({ ui.Icon("file"):font(22):color("accent") }):width(40):height(40),
			ui.Column({
				ui.Text(file.name):lineLimit(1):truncate("middle"),
				ui.Text(size(file.bytes)):font("footnote"):color("secondary"),
			})
				:align("leading")
				:gap(2)
				:frame({ maxWidth = math.huge, align = "leading" }),
		}):gap(12))
			:onTap(function()
				if isPicking then
					ui.phone.finishPicking({ name = file.name, file = file.name })
				else
					open(file.name)
				end
			end)
			:describe({ role = "button" })
	end

	local function list(): ui.View
		if not isRead.value then
			return ui.Spacer()
		elseif #files.value == 0 then
			return ui.Notice(say({ en = "No files yet", vi = "Chưa có tệp" }), {
				icon = "folder",
				message = say({
					en = "Files that you save from other apps will appear here.",
					vi = "Tệp bạn lưu từ ứng dụng khác sẽ xuất hiện ở đây.",
				}),
			})
		end
		local found: { newPictures.File } = {}
		for _, file in files.value do
			if string.find(fold(file.name), fold(words.value), 1, true) then
				table.insert(found, file)
			end
		end
		if #found == 0 then
			return ui.Notice(say({ en = "Nothing found", vi = "Không tìm thấy" }), { icon = "search" })
		end
		return ui.List(found, function(file)
			return file.name
		end, row)
	end

	local function home(): ui.View
		local screen = ui.Screen(
			if isPicking then say({ en = "Choose a file", vi = "Chọn tệp" }) else say({ en = "Files", vi = "Tệp" }),
			{ list() }
		):searchable(words, say({ en = "File name", vi = "Tên tệp" }))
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

	local function content(name: string): ui.View
		local now = opened.value
		if now.state == "picture" then
			return Viewer({ whole = pictures.whole, label = name })
		elseif now.state == "text" then
			return ui.Scroll("vertical", {
				ui.Text(now.text):selectable():padding(16):frame({ maxWidth = math.huge, align = "leading" }),
			}):frame({ maxWidth = math.huge, maxHeight = math.huge })
		elseif now.state == "loading" then
			return ui.Progress():frame({ maxWidth = math.huge, maxHeight = math.huge })
		end
		return ui.Notice(say({ en = "Can't show this file", vi = "Không hiển thị được tệp này" }), {
			icon = "file",
			message = say({
				en = `Files shows pictures and short texts. This file has {size(bytesOf(name))}.`,
				vi = `Ứng dụng Tệp hiển thị ảnh và văn bản ngắn. Tệp này có {size(bytesOf(name))}.`,
			}),
		})
	end

	local function details(name: string): ui.View
		return ui.Screen(name, { content(name) }):toolbar({
			{
				view = ui.Button(ui.Icon("delete"):font(22):padding(8), function()
					deleting.value = true
				end):describe({ label = say({ en = "Delete", vi = "Xóa" }) }),
			},
		})
	end

	local function remove()
		if ui.files.delete(path.items[1]) then
			path:set({})
			refresh()
		end
	end

	return function()
		return look.app(
			ui.Navigation(path, home, details)
				:task(function()
					if ui.env.phase == "active" then
						refresh()
					end
				end, ui.env.phase)
				:onChange(path.items[1] or "", function(name: string)
					pictures.open(if isPicture(name) then name else nil)
				end)
				:choices(deleting, {
					title = say({ en = "Delete this file?", vi = "Xóa tệp này?" }),
					actions = { { label = say({ en = "Delete file", vi = "Xóa tệp" }), role = "danger", run = remove } },
				}),
			TINT
		)
	end
end
