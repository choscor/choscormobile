--!strict

export type Reader = { sources: { [Source]: true }, invalidate: (Reader) -> (), acts: boolean? }
export type Source = { readers: { [Reader]: true } }

export type State<T> = { value: T }
export type Computed<T> = { read value: T }
export type List<T> = {
	read items: { read T },
	add: (self: List<T>, item: T) -> (),
	insert: (self: List<T>, index: number, item: T) -> (),
	remove: (self: List<T>, index: number) -> (),
	move: (self: List<T>, from: number, to: number) -> (),
	set: (self: List<T>, items: { T }) -> (),
}

local reactive = {}
local current: Reader? = nil

local function track(source: Source)
	if current then
		source.readers[current] = true
		current.sources[source] = true
	end
end

local function announce(source: Source)
	for reader in table.clone(source.readers) do
		reader:invalidate()
	end
end

local function refuseWhileDrawing(level: number)
	if current and not current.acts then
		error("state can't change while a screen is being described; change it in an action instead", level + 1)
	end
end

function reactive.source(): Source
	return { readers = {} }
end

function reactive.forget(reader: Reader)
	for source in reader.sources do
		source.readers[reader] = nil
	end
	table.clear(reader.sources)
end

function reactive.watch<T>(reader: Reader, work: () -> T): T
	reactive.forget(reader)
	local outer = current
	current = reader
	local succeeded, result = pcall(work)
	current = outer
	if not succeeded then
		error(result, 0)
	end
	return result
end

function reactive.untracked<T>(work: () -> T): T
	local outer = current
	current = nil
	local succeeded, result = pcall(work)
	current = outer
	if not succeeded then
		error(result, 0)
	end
	return result
end

function reactive.reader(): Reader?
	return current
end

reactive.track = track
reactive.announce = announce

local stateRules = {
	__index = function(self: any, name: string)
		if name ~= "value" then
			error(`a state has a value, not '{name}'`, 2)
		end
		track(self)
		return self.cell[1]
	end,
	__newindex = function(self: any, name: string, new: any)
		if name ~= "value" then
			error(`a state has a value, not '{name}'`, 2)
		end
		refuseWhileDrawing(2)
		if self.cell[1] ~= new then
			self.cell[1] = new
			announce(self)
		end
	end,
}

function reactive.state<T>(initial: T): State<T>
	return setmetatable({ readers = {}, cell = { initial } }, stateRules) :: any
end

local function readOnly(_: any, _name: string)
	error("this value is worked out from others, so it can't be set", 2)
end

function reactive.computed<T>(work: () -> T): Computed<T>
	local source = reactive.source()
	local fresh = false
	local stored: any = nil
	local reader: Reader = {
		sources = {},
		invalidate = function()
			if fresh then
				fresh = false
				announce(source)
			end
		end,
	}
	return setmetatable({}, {
		__index = function(_, name: string)
			if name ~= "value" then
				error(`a computed value has a value, not '{name}'`, 2)
			end
			track(source)
			if not fresh then
				stored = reactive.watch(reader, work)
				fresh = true
			end
			return stored
		end,
		__newindex = readOnly,
	}) :: any
end

function reactive.part<T>(get: () -> T, set: (T) -> ()): State<T>
	return setmetatable({}, {
		__index = function(_, name: string)
			if name ~= "value" then
				error(`a state has a value, not '{name}'`, 2)
			end
			return get()
		end,
		__newindex = function(_, name: string, new: any)
			if name ~= "value" then
				error(`a state has a value, not '{name}'`, 2)
			end
			set(new)
		end,
	}) :: any
end

local listMethods = {}

local function edit(list: any, change: ({ any }) -> ())
	refuseWhileDrawing(3)
	local items = table.clone(list.stored)
	change(items)
	list.stored = table.freeze(items)
	announce(list)
end

local function checkPlace(index: number, last: number)
	if index % 1 ~= 0 or index < 1 or index > last then
		error(`there is no place {index} in a list with {last} places`, 3)
	end
end

function listMethods.add(self: any, item: any)
	edit(self, function(items)
		table.insert(items, item)
	end)
end

function listMethods.insert(self: any, index: number, item: any)
	checkPlace(index, #self.stored + 1)
	edit(self, function(items)
		table.insert(items, index, item)
	end)
end

function listMethods.remove(self: any, index: number)
	checkPlace(index, #self.stored)
	edit(self, function(items)
		table.remove(items, index)
	end)
end

function listMethods.move(self: any, from: number, to: number)
	checkPlace(from, #self.stored)
	checkPlace(to, #self.stored)
	edit(self, function(items)
		table.insert(items, to, table.remove(items, from))
	end)
end

function listMethods.set(self: any, new: { any })
	refuseWhileDrawing(2)
	self.stored = table.freeze(table.clone(new))
	announce(self)
end

local listRules = {
	__index = function(self: any, name: string)
		if name == "items" then
			track(self)
			return self.stored
		end
		return (listMethods :: any)[name] or error(`a list has no '{name}'`, 2)
	end,
	__newindex = function()
		error("use add, insert, remove, move or set to change a list", 2)
	end,
}

function reactive.list<T>(initial: { T }): List<T>
	return setmetatable({ readers = {}, stored = table.freeze(table.clone(initial)) }, listRules) :: any
end

return reactive
