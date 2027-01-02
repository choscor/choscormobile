--!strict
local look = require("./shared/look")
local say = require("./shared/words")
local ui = require("@choscormobile/ui")

type Offer = { version: number, pieces: number }
type Stage = "start" | "looking" | "newest" | "offered" | "installing" | "done" | "noAnswer" | "refused" | "failed"

local MOST_PIECES = 64
local SECONDS_BETWEEN_LOOKS = 0.1

local stage: ui.State<Stage> = ui.state("start" :: Stage)
local offer: ui.State<Offer | false> = ui.state(false :: Offer | false)
local arrived = ui.state(0)

local function find(address: string, running: number)
	stage.value = "looking"
	local answer = ui.fetch(`{address}/version`)
	if not answer or answer.status ~= 200 then
		stage.value = "noAnswer"
		return
	end
	local version, pieces = string.match(answer.body, "^(%d+) (%d+)%s*$")
	local found = { version = tonumber(version) or 0, pieces = tonumber(pieces) or 0 }
	if found.version <= running or found.pieces < 1 or found.pieces > MOST_PIECES then
		stage.value = "newest"
		return
	end
	offer.value = table.freeze(found)
	stage.value = "offered"
	print(`system {found.version} can be installed`)
end

local function carryOut(step: string, piece: string?): string
	local progress = ui.settings.updateSystem(step, piece)
	while progress == "working" do
		ui.wait(SECONDS_BETWEEN_LOOKS)
		progress = ui.settings.updateSystem("look")
	end
	return progress or "failed"
end

local function install(address: string, wanted: Offer)
	stage.value = "installing"
	arrived.value = 0
	local progress = carryOut("start")
	for piece = 1, wanted.pieces do
		if progress ~= "ready" then
			break
		end
		local answer = ui.fetch(`{address}/system-{wanted.version}-{piece}`)
		if not answer or answer.status ~= 200 then
			stage.value = "noAnswer"
			return
		end
		progress = carryOut("add", answer.body)
		arrived.value = piece
	end
	if progress == "ready" then
		progress = carryOut("finish")
	end
	stage.value = if progress == "done" then "done" elseif progress == "refused" then "refused" else "failed"
end

local function words(): string
	local now = stage.value
	local found = offer.value
	if now == "looking" then
		return say({ en = "Looking for an update", vi = "Đang tìm bản cập nhật" })
	elseif now == "newest" then
		return say({ en = "This phone has the newest system.", vi = "Điện thoại đang dùng hệ thống mới nhất." })
	elseif now == "offered" and found then
		return say({
			en = `System {found.version} is ready to install. You can keep using the phone meanwhile.`,
			vi = `Có thể cài hệ thống {found.version}. Bạn vẫn dùng được điện thoại trong lúc cài.`,
		})
	elseif now == "installing" and found then
		return say({
			en = `Installing, {arrived.value} of {found.pieces} parts. Keep Settings open.`,
			vi = `Đang cài, {arrived.value} trên {found.pieces} phần. Hãy để Cài đặt mở.`,
		})
	elseif now == "done" then
		return say({
			en = "Installed. Turn the phone off and on to start it. If it fails three times, the phone goes back to this system.",
			vi = "Đã cài. Hãy tắt rồi bật lại điện thoại để dùng. Nếu hỏng ba lần, điện thoại quay lại hệ thống này.",
		})
	elseif now == "noAnswer" then
		return say({ en = "The update can't be reached. Try again later.", vi = "Không tải được bản cập nhật. Hãy thử lại sau." })
	elseif now == "refused" then
		return say({
			en = "The phone refused this update because it is damaged, not newer or not from its maker.",
			vi = "Điện thoại từ chối bản cập nhật này vì nó bị hỏng, không mới hơn hoặc không do nhà làm ra điện thoại ký.",
		})
	elseif now == "failed" then
		return say({ en = "The update could not be installed.", vi = "Không cài được bản cập nhật." })
	end
	return say({
		en = "An update starts only if the phone's maker signed it.",
		vi = "Bản cập nhật chỉ chạy khi có chữ ký của nhà làm ra điện thoại.",
	})
end

local function update(system: ui.StoredSystem): ui.View
	local address = system.updates or ""
	local now, found = stage.value, offer.value
	local isBusy = now == "looking" or now == "installing"
	return ui.Form({
		ui.Section({}, {
			ui.Value(say({ en = "System", vi = "Hệ thống" }), tostring(system.version)),
		}),
		ui.Section({ footer = words() }, {
			if now == "offered" and found
				then ui.Button(say({ en = "Install", vi = "Cài đặt" }), function()
					install(address, found)
				end):style(look.Line)
				else ui.Button(say({ en = "Look for an update", vi = "Tìm bản cập nhật" }), function()
					find(address, system.version)
				end):disabled(isBusy or now == "done"):style(look.Line),
		}):style(look.Rows),
	})
end

return update
