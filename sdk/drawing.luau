--!strict

local view = require("@choscormobile/view")

local drawing = {}
local modifiers = view.modifiers

local PLACES = {
	center = { 0.5, 0.5 },
	top = { 0.5, 0 },
	bottom = { 0.5, 1 },
	leading = { 0, 0.5 },
	trailing = { 1, 0.5 },
	topLeading = { 0, 0 },
	topTrailing = { 1, 0 },
	bottomLeading = { 0, 1 },
	bottomTrailing = { 1, 1 },
}

local function place(name: any, usual: string): (number, number)
	local chosen = name or usual
	if type(chosen) == "table" then
		return chosen.x, chosen.y
	end
	local found = (PLACES :: any)[chosen]
	if not found then
		error(`there is no place '{chosen}' in a gradient`, 3)
	end
	return found[1], found[2]
end

local function gradient(spread: number, colors: { any }, places: { number }): any
	if type(colors) ~= "table" or #colors < 2 or #colors > 32 then
		error("a gradient needs 2 to 32 colors", 3)
	end
	local stops = {}
	for index, color in colors do
		stops[index] = if type(color) == "table" and color.at
			then { at = math.clamp(color.at, 0, 1), color = color.color }
			else { at = (index - 1) / (#colors - 1), color = color }
	end
	return table.freeze({ spread = spread, places = places, stops = stops })
end

function drawing.linearGradient(colors: { any }, from: any, to: any): any
	local x1, y1 = place(from, "top")
	local x2, y2 = place(to, "bottom")
	return gradient(0, colors, { x1, y1, x2, y2 })
end

function drawing.radialGradient(colors: { any }, radius: number, center: any): any
	if type(radius) ~= "number" or radius <= 0 then
		error("a radial gradient needs a radius", 2)
	end
	local x, y = place(center, "center")
	return gradient(1, colors, { x, y, 0, radius })
end

function drawing.angularGradient(colors: { any }, start: number?, center: any): any
	local x, y = place(center, "center")
	return gradient(2, colors, { x, y, start or 0 })
end

local function shape(outline: number): any
	local made = view.new("Shape")
	made.outline = outline
	made.line = 0
	made.steps = false
	made.from = 0
	made.to = 1
	return made
end

function drawing.Rectangle(): any
	return shape(0)
end

function drawing.Capsule(): any
	return shape(1)
end

function drawing.Circle(): any
	return shape(2)
end

function drawing.Ellipse(): any
	return shape(3)
end

local pen = {}
pen.__index = pen

local function step(self: any, ...: number)
	for index = 2, select("#", ...) do
		if type((select(index, ...))) ~= "number" then
			error("a path needs numbers", 3)
		end
	end
	table.insert(self.steps, { ... })
	return self
end

function pen.move(self: any, x: number, y: number)
	return step(self, 0, x, y)
end

function pen.line(self: any, x: number, y: number)
	return step(self, 1, x, y)
end

function pen.quad(self: any, controlX: number, controlY: number, x: number, y: number)
	return step(self, 2, controlX, controlY, x, y)
end

function pen.curve(self: any, x1: number, y1: number, x2: number, y2: number, x: number, y: number)
	return step(self, 3, x1, y1, x2, y2, x, y)
end

function pen.close(self: any)
	return step(self, 4)
end

function pen.arc(self: any, x: number, y: number, radius: number, from: number, to: number)
	local pieces = math.max(math.ceil(math.abs(to - from) / 90), 1)
	local turn = math.rad(to - from) / pieces
	local reach = 4 / 3 * math.tan(turn / 4) * radius
	local angle = math.rad(from)
	local startX, startY = x + radius * math.cos(angle), y + radius * math.sin(angle)
	step(self, if #self.steps == 0 then 0 else 1, startX, startY)
	for _ = 1, pieces do
		local after = angle + turn
		local endX, endY = x + radius * math.cos(after), y + radius * math.sin(after)
		step(
			self,
			3,
			startX - reach * math.sin(angle),
			startY + reach * math.cos(angle),
			endX + reach * math.sin(after),
			endY - reach * math.cos(after),
			endX,
			endY
		)
		angle, startX, startY = after, endX, endY
	end
	return self
end

function drawing.Path(room: any, draw: (any) -> ()): any
	if type(room) ~= "table" or type(room.width) ~= "number" or type(room.height) ~= "number" then
		error("a path needs the width and height it is drawn in", 2)
	end
	local lines = setmetatable({ steps = {} }, pen) :: any
	draw(lines)
	local made = shape(4)
	made.room = room
	made.steps = lines.steps
	return made
end

local function needShape(self: any, name: string)
	if self.kind ~= "Shape" then
		error(`only a shape has a {name}`, 3)
	end
end

function modifiers.fill(self, paint)
	needShape(self, "fill")
	if type(paint) == "table" and paint.stops then
		self.look.gradient = paint
		return self
	end
	return self:color(paint)
end

function modifiers.stroke(self, paint, width)
	needShape(self, "stroke")
	local stroke: any = if type(width) == "table" then width else { width = width }
	self.line = stroke.width or 1
	self.stroke = stroke
	return self:fill(paint)
end

function modifiers.trim(self, from, to)
	needShape(self, "trim")
	self.from = math.clamp(from, 0, 1)
	self.to = math.clamp(to, 0, 1)
	return self
end

function drawing.Grid(columns: any, children: { any }): any
	local fits = if type(columns) == "table" then columns.min else columns
	if type(fits) ~= "number" or fits < 1 then
		error("a grid needs a number of columns, or { min = width } to fit as many as it can", 2)
	end
	local made = view.new("Grid", children)
	made.columns = columns
	return made
end

return drawing
