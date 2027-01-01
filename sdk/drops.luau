--!strict

local controls = require("@choscormobile/controls") :: any
local env = require("@choscormobile/env")
local reactive = require("@choscormobile/reactive")
local system = require("@choscormobile/system") :: any
local task = require("@choscormobile/task")
local view = require("@choscormobile/view")
local words = require("@choscormobile/words")

local drops = {}
local component, modifiers = view.component, view.modifiers
local stack = controls.Stack
local WHOLE = { maxWidth = math.huge, maxHeight = math.huge }
local OPEN_AFTER = 0.7

type Place = { x: number, y: number }
type Target = { area: any, options: any, isOver: any, waiting: any }

local targets: { Target } = {}
local carried = reactive.state(nil :: any)

local function inside(area: any, at: Place): boolean
	return at.x >= area.x and at.x < area.x + area.width and at.y >= area.y and at.y < area.y + area.height
end

local function accepted(target: Target, items: { any }): { any }
	local accepts: ((any) -> boolean)? = target.options.accepts
	if not accepts then
		return items
	end
	local fitting = {}
	for _, item in items do
		if accepts(item) then
			table.insert(fitting, item)
		end
	end
	return fitting
end

local function leave(target: Target)
	target.isOver.value = false
	if target.waiting then
		target.waiting:cancel()
		target.waiting = nil
	end
	local moved: ((Place?) -> ())? = target.options.onMove
	if moved then
		moved(nil)
	end
end

local function findTarget(at: Place, items: { any }): Target?
	local found: Target? = nil
	local least = math.huge
	for _, target in targets do
		local area = target.area
		if area and inside(area, at) and area.width * area.height < least and #accepted(target, items) > 0 then
			found, least = target, area.width * area.height
		end
	end
	return found
end

local function hover(now: any, at: Place?)
	local target = if at then findTarget(at, now.items) else nil
	local before: Target? = now.over
	if before ~= target then
		now.over = target
		if before then
			leave(before)
		end
		if target then
			target.isOver.value = true
			local opens: (() -> ())? = target.options.opens
			if opens then
				target.waiting = task.start(function()
					task.wait(OPEN_AFTER)
					target.waiting = nil
					opens()
				end)
			end
		end
	end
	if target and at then
		local moved: ((Place?) -> ())? = target.options.onMove
		if moved then
			moved({ x = at.x - target.area.x, y = at.y - target.area.y })
		end
	end
end

local function drop(now: any, target: Target?, at: Place?): boolean
	hover(now, nil)
	carried.value = nil
	if not target then
		return false
	end
	local area = target.area
	local place = if at and area then { x = at.x - area.x, y = at.y - area.y } else { x = 0, y = 0 }
	return target.options.onDrop(accepted(target, now.items), place) ~= false
end

local function blank(): any
	return stack({}):width(48):height(48):border("text"):background("background")
end

local Draggable = component(function(props)
	local area: any = nil
	local at = reactive.state(nil :: any)
	local now: any = nil
	local function read(): { any }
		local all: (() -> { any })? = props.options.all
		if all then
			return all()
		end
		return { props.value }
	end
	local function finish(isDropped: boolean)
		now = nil
		at.value = nil
		local ended: ((boolean) -> ())? = props.options.onEnd
		if ended then
			ended(isDropped)
		end
	end
	return function()
		local options = props.options
		local place = at.value
		local made = stack({ props.view })
			:onResize(function(found)
				area = found
			end)
			:onDrag(function(drag, ended)
				if not area then
					return
				end
				local here = { x = area.x + drag.at.x, y = area.y + drag.at.y }
				if not now then
					if ended then
						return
					end
					now = { items = read() }
					system.buzz()
				end
				if ended then
					local target = if drag.cancelled then nil else findTarget(here, now.items)
					finish(drop(now, target, here))
					return
				end
				at.value = here
				hover(now, here)
			end, "held")
			:onDisappear(function()
				if now then
					drop(now, nil, nil)
					finish(false)
				end
			end)
		if env.values.screenReader then
			made
				:onTap(function()
					carried.value = { items = read(), finish = finish }
					system.announce(words("Picked up. Choose where to drop it."))
				end)
				:describe({ hint = words("Double tap to pick up") })
		end
		if place then
			made:opacity(0.4)
			local preview: () -> any = options.preview or blank
			made:present(
				stack({ stack({ preview() }):position(place.x, place.y) })
					:frame(WHOLE)
					:align("topLeading")
					:touchable(false)
					:describe({ hidden = true })
			)
		end
		return made
	end
end)

local DropTarget = component(function(props)
	local own = reactive.state(false)
	local target: Target = { area = nil, options = props.options, isOver = props.options.over or own, waiting = nil }
	return function()
		target.options = props.options
		local made = stack({ props.view })
			:onResize(function(found)
				target.area = found
			end)
			:onAppear(function()
				table.insert(targets, target)
			end)
			:onDisappear(function()
				local index = table.find(targets, target)
				if index then
					table.remove(targets, index)
				end
				leave(target)
			end)
		local held = env.values.screenReader and carried.value
		if held and #accepted(target, held.items) > 0 then
			made
				:onTap(function()
					held.finish(drop(held, target, nil))
				end)
				:describe({ hint = words("Double tap to drop here") })
		end
		return made
	end
end)

function modifiers.draggable(self, value, options)
	return Draggable({ view = self, value = value, options = options or {} })
end

function modifiers.dropTarget(self, options)
	if type(options) ~= "table" or type(options.onDrop) ~= "function" then
		error("dropTarget needs an onDrop function", 2)
	end
	return DropTarget({ view = self, options = options })
end

return drops
