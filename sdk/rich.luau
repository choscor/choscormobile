--!strict

local controls = require("@choscormobile/controls") :: any
local env = require("@choscormobile/env")
local reactive = require("@choscormobile/reactive")
local system = require("@choscormobile/system") :: any
local view = require("@choscormobile/view")
local words = require("@choscormobile/words")

local rich = {}
local component, modifiers, styled = view.component, view.modifiers, view.styled
local text, row, column, stack = controls.Text, controls.Row, controls.Column, controls.Stack
local FILL = { maxWidth = math.huge }
local WHOLE = { maxWidth = math.huge, maxHeight = math.huge }
local MOST_MATCHES = 1000

type Piece = { text: string, bold: boolean?, italic: boolean?, strike: boolean?, code: boolean?, link: string?, match: number? }
type Found = { from: number, to: number, link: string }

local MARKS: { { mark: string, name: string } } = {
	{ mark = "**", name = "bold" },
	{ mark = "~~", name = "strike" },
	{ mark = "`", name = "code" },
	{ mark = "*", name = "italic" },
	{ mark = "_", name = "italic" },
}

local function readMarks(source: string, style: any, into: { Piece })
	local at = 1
	local plain = 1
	local function flush(to: number)
		if to >= plain then
			local piece: any = table.clone(style)
			piece.text = string.sub(source, plain, to)
			table.insert(into, piece)
		end
	end
	while at <= #source do
		local label, address, after = string.match(source, "^%[([^%]]+)%]%(([^%s%)]+)%)()", at)
		if label and address and after then
			flush(at - 1)
			local inner: any = table.clone(style)
			inner.link = address
			readMarks(label, inner, into)
			at = after :: any
			plain = at
			continue
		end
		local isMarked = false
		for _, known in MARKS do
			local size = #known.mark
			if string.sub(source, at, at + size - 1) ~= known.mark or string.match(source, "^%s", at + size) then
				continue
			elseif known.mark == "_" and at > 1 and string.match(source, "^%w", at - 1) then
				continue
			end
			local close = string.find(source, known.mark, at + size, true)
			if close and close > at + size then
				flush(at - 1)
				local inner: any = table.clone(style)
				inner[known.name] = true
				local content = string.sub(source, at + size, close - 1)
				if known.name == "code" then
					inner.text = content
					table.insert(into, inner)
				else
					readMarks(content, inner, into)
				end
				at = close + size
				plain = at
				isMarked = true
				break
			end
		end
		if not isMarked then
			at += 1
		end
	end
	flush(#source)
end

local DETECTORS: { { name: string, pattern: string, link: (string) -> string? } } = {
	{
		name = "link",
		pattern = "%f[%w]https?://[^%s<>\"]+",
		link = function(found)
			return found
		end,
	},
	{
		name = "link",
		pattern = "%f[%w]www%.[%w%-]+%.[^%s<>\"]+",
		link = function(found)
			return `https://{found}`
		end,
	},
	{
		name = "email",
		pattern = "%f[%w][%w%.%+%-_]+@[%w%-]+%.[%w%.%-]*%w",
		link = function(found)
			return `mailto:{found}`
		end,
	},
	{
		name = "phone",
		pattern = "%+?%f[%d]%d[%d %.%-]+%d",
		link = function(found)
			local digits = string.gsub(found, "[^%d%+]", "")
			return if #digits >= 9 and #digits <= 16 then `tel:{digits}` else nil
		end,
	},
}

local function detect(source: string, kinds: { [string]: boolean }): { Found }
	local all: { Found } = {}
	for _, detector in DETECTORS do
		if not kinds[detector.name] then
			continue
		end
		local at = 1
		while true do
			local from, to = string.find(source, detector.pattern, at)
			if not from or not to then
				break
			end
			while to > from and string.match(source, "^[%.,;:!%?%)]", to) do
				to -= 1
			end
			at = to + 1
			local link = detector.link(string.sub(source, from, to))
			local overlaps = false
			for _, other in all do
				overlaps = overlaps or (from <= other.to and to >= other.from)
			end
			if link and not overlaps then
				table.insert(all, { from = from, to = to, link = link })
			end
		end
	end
	table.sort(all, function(left: Found, right: Found)
		return left.from < right.from
	end)
	return all
end

local function addLinks(pieces: { Piece }, kinds: { [string]: boolean }): { Piece }
	local made: { Piece } = {}
	for _, piece in pieces do
		if piece.link or piece.code then
			table.insert(made, piece)
			continue
		end
		local at = 1
		local function add(from: number, to: number, link: string?)
			if to >= from then
				local part: any = table.clone(piece)
				part.text, part.link = string.sub(piece.text, from, to), link
				table.insert(made, part)
			end
		end
		for _, found in detect(piece.text, kinds) do
			add(at, found.from - 1, nil)
			add(found.from, found.to, found.link)
			at = found.to + 1
		end
		add(at, #piece.text, nil)
	end
	return made
end

local function matches(source: string, query: string): { number }
	local all: { number } = {}
	if query == "" then
		return all
	end
	local low, wanted = string.lower(source), string.lower(query)
	local at = 1
	while #all < MOST_MATCHES do
		local from, to = string.find(low, wanted, at, true)
		if not from or not to then
			break
		end
		table.insert(all, from)
		at = to + 1
	end
	return all
end

local function joined(pieces: { Piece }): string
	local all = {}
	for index, piece in pieces do
		all[index] = piece.text
	end
	return table.concat(all)
end

local function addMatches(pieces: { Piece }, query: string): { Piece }
	local starts = matches(joined(pieces), query)
	if #starts == 0 then
		return pieces
	end
	local made: { Piece } = {}
	local passed = 0
	local next = 1
	for _, piece in pieces do
		local at = 1
		while at <= #piece.text do
			local start = starts[next]
			local from = if start then start - passed else math.huge
			local to = from + #query - 1
			local part: any = table.clone(piece)
			local stop: number
			if from > at then
				stop = math.min(from - 1, #piece.text)
			else
				stop = math.min(to, #piece.text)
				part.match = next
				if to <= #piece.text then
					next += 1
				end
			end
			part.text = string.sub(piece.text, at, stop)
			table.insert(made, part)
			at = stop + 1
		end
		passed += #piece.text
	end
	return made
end

local finderKey = view.key("finder", nil :: any)

function rich.finder(): any
	local finder = {
		shown = reactive.state(false),
		query = reactive.state(""),
		current = reactive.state(1),
		texts = reactive.state({} :: { any }),
	}
	local function count(): number
		local total = 0
		for _, entry in finder.texts.value do
			total += #matches(entry.text, finder.query.value)
		end
		return total
	end
	local function go(by: number)
		local total = count()
		if total == 0 then
			return
		end
		finder.current.value = (finder.current.value - 1 + by) % total + 1
		local left = finder.current.value
		for _, entry in finder.texts.value do
			left -= #matches(entry.text, finder.query.value)
			if left <= 0 then
				if entry.show then
					entry.show()
				end
				return
			end
		end
	end
	local made: any = finder
	made.count = count
	made.next = function(_: any)
		go(1)
	end
	made.previous = function(_: any)
		go(-1)
	end
	return made
end

local RichText = component(function(props)
	local me: any = {}
	local function register(finder: any, source: string)
		if not finder then
			return
		end
		local after = {}
		local isKnown = false
		for _, entry in finder.texts.value do
			if entry.me == me then
				isKnown = true
				entry = { me = me, text = source, show = props.options.show }
			end
			table.insert(after, entry)
		end
		if not isKnown then
			table.insert(after, { me = me, text = source, show = props.options.show })
		end
		finder.texts.value = after
	end
	return function()
		local options = props.options
		local pieces: { Piece } = {}
		if options.marks == false then
			pieces[1] = { text = props.text }
		else
			readMarks(props.text, {}, pieces)
		end
		if options.links ~= false then
			local kinds: { [string]: boolean } = { link = true, email = true, phone = true }
			if options.links then
				kinds = {}
				for _, name in options.links do
					kinds[name] = true
				end
			end
			pieces = addLinks(pieces, kinds)
		end
		local finder = view.use(finderKey)
		local source = joined(pieces)
		local before = 0
		if finder and finder.shown.value then
			for _, entry in finder.texts.value do
				if entry.me == me then
					break
				end
				before += #matches(entry.text, finder.query.value)
			end
			pieces = addMatches(pieces, finder.query.value)
		end
		local catch = view.use(controls.linkKey)
		local spans = {}
		for index, piece in pieces do
			local span = text(piece.text)
			if piece.bold then
				span:bold()
			end
			if piece.italic then
				span:italic()
			end
			if piece.strike then
				span:strikethrough()
			end
			if piece.code then
				span:evenDigits():background("surface")
			end
			if piece.match then
				span:background({ color = "accent", opacity = if before + piece.match == finder.current.value then 0.6 else 0.25 })
			end
			local link = piece.link
			if link then
				span:underline()
					:onTap(function()
						if catch(link) == false then
							system.openLink(link)
						end
					end)
					:describe({ role = "link" })
			end
			spans[index] = span
		end
		return stack({ text(spans) })
			:onAppear(function()
				register(finder, source)
			end)
			:onChange(source, function(now)
				register(finder, now)
			end)
			:onDisappear(function()
				if finder then
					local after = {}
					for _, entry in finder.texts.value do
						if entry.me ~= me then
							table.insert(after, entry)
						end
					end
					finder.texts.value = after
				end
			end)
	end
end)

function rich.RichText(source: string, options: any): any
	if type(source) ~= "string" then
		error("RichText needs its words as text", 2)
	end
	return RichText({ text = source, options = options or {} })
end

local findKey, FindStyle = styled("find", function(given)
	return row({
		controls.Icon("search"),
		given.field,
		text(given.place):font("footnote"),
		controls.Button(controls.Icon("up"), given.previous):describe({ label = words("Previous") }),
		controls.Button(controls.Icon("down"), given.next):describe({ label = words("Next") }),
		controls.Button(words("Done"), given.close),
	})
		:gap(12)
		:padding({ leading = 16, trailing = 16, top = 8, bottom = 8 })
end)
rich.FindStyle = FindStyle

local FindBar = component(function(props)
	local focused = reactive.state(true)
	return function()
		local finder = props.finder
		local total = finder.count()
		local function close()
			finder.query.value = ""
			finder.shown.value = false
		end
		return view.use(findKey)({
			field = controls
				.TextField(words("Search"), finder.query)
				:focused(focused)
				:submitLabel("search")
				:onSubmit(function()
					finder:next()
				end)
				:onChange(finder.query.value, function()
					finder.current.value = 1
				end)
				:frame(FILL),
			place = if finder.query.value == "" then "" elseif total == 0 then "0" else `{math.min(finder.current.value, total)}/{total}`,
			previous = function()
				finder:previous()
			end,
			next = function()
				finder:next()
			end,
			close = close,
		})
	end
end)

local Findable = component(function(props)
	return function()
		local finder = props.finder
		return column({
			stack({ props.view }):provide(finderKey, finder):id("content"),
			if finder.shown.value then FindBar({ finder = finder }):id("bar") else false,
		})
	end
end)

function modifiers.findBar(self, finder)
	if type(finder) ~= "table" or not finder.texts then
		error("findBar needs a ui.finder()", 2)
	end
	return Findable({ view = self, finder = finder })
end

local Effect = component(function(props)
	local place = reactive.state(nil :: any)
	return function()
		local made = stack({ props.view })
		local change: (any, any) -> any = props.change
		return stack({ if place.value then change(made, place.value) else made }):onResize(function(area)
			place.value = area
		end)
	end
end)

function modifiers.effect(self, change)
	if type(change) ~= "function" then
		error("effect needs a function that gets the view and its place on the screen", 2)
	end
	return Effect({ view = self, change = change })
end

local containerKey = view.key("container", nil :: any)

local Container = component(function(props)
	local size = reactive.state(nil :: any)
	return function()
		return stack({ props.view })
			:frame(WHOLE)
			:onResize(function(area)
				local before = size.value
				if not before or before.width ~= area.width or before.height ~= area.height then
					size.value = { width = area.width, height = area.height }
				end
			end)
			:provide(containerKey, size)
	end
end)

function modifiers.container(self)
	return Container({ view = self })
end

local Relative = component(function(props)
	return function()
		local found = view.use(containerKey)
		local room = (found and found.value) or env.values
		local made = stack({ props.view })
		local share: (number) -> number = props.share
		if props.axis ~= "vertical" then
			made:width(math.max(share(room.width), 0))
		end
		if props.axis ~= "horizontal" then
			made:height(math.max(share(room.height), 0))
		end
		return made
	end
end)

function modifiers.relativeFrame(self, axis, share)
	if axis ~= "horizontal" and axis ~= "vertical" and axis ~= "both" then
		error("relativeFrame needs 'horizontal', 'vertical' or 'both'", 2)
	end
	local given: any = share or 1
	return Relative({
		view = self,
		axis = axis,
		share = if type(given) == "function" then given else function(length: number)
			return length * given
		end,
	})
end

local Guided = component(function(props)
	local size = reactive.state({ width = 0, height = 0 } :: any)
	return function()
		local guide: (any) -> number = props.guide
		local shift = -guide(size.value)
		local isAcross = props.edge == "leading" or props.edge == "trailing" or props.edge == "center"
		if props.edge == "trailing" then
			shift += size.value.width
		elseif props.edge == "bottom" then
			shift += size.value.height
		elseif props.edge == "center" then
			shift += size.value.width / 2
		end
		return stack({
			stack({ props.view }):onResize(function(area)
				if size.value.width ~= area.width or size.value.height ~= area.height then
					size.value = { width = area.width, height = area.height }
				end
			end),
		}):offset(if isAcross then shift else 0, if isAcross then 0 else shift)
	end
end)

local GUIDES: { [string]: true } = { leading = true, trailing = true, center = true, top = true, bottom = true }

function modifiers.alignGuide(self, edge, guide)
	if not GUIDES[edge] or type(guide) ~= "function" then
		error("alignGuide needs 'leading', 'trailing', 'center', 'top' or 'bottom', and a function that gets the size", 2)
	end
	return Guided({ view = self, edge = edge, guide = guide })
end

return rich
