--!strict
local ui = require("@choscormobile/ui")

export type Slots<T> = {
	read keys: () -> { number },
	read get: (number) -> T,
	read set: (number, T) -> (),
	read add: (T) -> number,
	read remove: (number) -> (),
}

return function<T>(name: string, empty: T): Slots<T>
	local used = ui.saved(`{name} used`, {} :: { number })

	local function at(key: number): ui.State<T>
		return ui.saved(`{name} {key}`, empty)
	end

	return table.freeze({
		keys = function(): { number }
			return used.value
		end,
		get = function(key: number): T
			return at(key).value
		end,
		set = function(key: number, value: T)
			at(key).value = value
		end,
		add = function(value: T): number
			local key = 1
			while table.find(used.value, key) do
				key += 1
			end
			at(key).value = value
			local longer = table.clone(used.value)
			table.insert(longer, key)
			used.value = table.freeze(longer)
			return key
		end,
		remove = function(key: number)
			local place = table.find(used.value, key)
			if not place then
				return
			end
			local shorter = table.clone(used.value)
			table.remove(shorter, place)
			used.value = table.freeze(shorter)
			at(key).value = empty
		end,
	})
end
