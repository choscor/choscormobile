--!strict

export type Sign = "+" | "-" | "*" | "/"
export type Step = { read value: number, read sign: Sign }
export type Sum = { read steps: { Step }, read entry: string, read result: number | false, read failed: boolean }

local MOST_DIGITS = 15

local sums = {}

local EMPTY: Sum = table.freeze({ steps = {}, entry = "", result = false :: number | false, failed = false })
sums.empty = EMPTY

local function change(sum: Sum, changes: { [string]: any }): Sum
	local made: any = table.clone(sum)
	for name, value in changes do
		made[name] = value
	end
	return table.freeze(made)
end

local function plain(value: number): string
	local shown = string.format("%.12g", value)
	if string.find(shown, "e", 1, true) then
		return shown
	end
	return if shown == "-0" then "0" else shown
end
sums.plain = plain

local function combine(left: number, sign: Sign, right: number): number
	if sign == "+" then
		return left + right
	elseif sign == "-" then
		return left - right
	elseif sign == "*" then
		return left * right
	end
	return left / right
end

local function total(steps: { Step }, last: number): number
	local sum = 0
	local sumSign: Sign = "+"
	local product = 0
	local productSign: Sign? = nil
	local function take(value: number, nextSign: Sign?)
		product = if productSign then combine(product, productSign, value) else value
		if nextSign == "*" or nextSign == "/" then
			productSign = nextSign
			return
		end
		sum = combine(sum, sumSign, product)
		sumSign = nextSign or "+"
		productSign = nil
	end
	for _, step in steps do
		take(step.value, step.sign)
	end
	take(last, nil)
	return sum
end

local function current(sum: Sum): number?
	return if sum.entry ~= "" then tonumber(sum.entry) else nil
end

local function goesOn(sum: Sum): Sum
	return if sum.result then change(EMPTY, { entry = plain(sum.result) }) else sum
end

local function started(sum: Sum): Sum
	return if sum.failed or sum.result then EMPTY else sum
end

function sums.digit(sum: Sum, digit: string): Sum
	local now = started(sum)
	local _, digits = string.gsub(now.entry, "%d", "")
	if digits >= MOST_DIGITS or string.find(now.entry, "e", 1, true) then
		return now
	end
	local entry = if now.entry == "0" then digit elseif now.entry == "-0" then `-{digit}` else now.entry .. digit
	return change(now, { entry = entry })
end

function sums.point(sum: Sum): Sum
	local now = started(sum)
	if string.find(now.entry, "[%.e]") then
		return now
	end
	return change(now, { entry = (if now.entry == "" or now.entry == "-" then `{now.entry}0` else now.entry) .. "." })
end

function sums.sign(sum: Sum, sign: Sign): Sum
	if sum.failed then
		return EMPTY
	end
	local now = goesOn(sum)
	local value = current(now)
	local steps = table.clone(now.steps)
	if value then
		table.insert(steps, table.freeze({ value = value, sign = sign }))
	elseif #steps > 0 then
		steps[#steps] = table.freeze({ value = steps[#steps].value, sign = sign })
	else
		table.insert(steps, table.freeze({ value = 0, sign = sign }))
	end
	return change(EMPTY, { steps = table.freeze(steps) })
end

function sums.negate(sum: Sum): Sum
	if sum.failed or not current(sum) then
		return sum
	end
	local now = goesOn(sum)
	local without = string.match(now.entry, "^%-(.*)$")
	return change(now, { entry = without or `-{now.entry}` })
end

function sums.percent(sum: Sum): Sum
	local now = goesOn(sum)
	local value = current(now)
	if now.failed or not value then
		return now
	end
	local last = now.steps[#now.steps]
	local part = value / 100
	if last and (last.sign == "+" or last.sign == "-") then
		local before = table.clone(now.steps)
		table.remove(before)
		part = total(before, last.value) * value / 100
	end
	return change(now, { entry = plain(part) })
end

function sums.erase(sum: Sum): Sum
	if sum.failed or sum.result then
		return EMPTY
	end
	if sum.entry ~= "" then
		local left = string.sub(sum.entry, 1, -2)
		return change(sum, { entry = if left == "-" or string.find(sum.entry, "e", 1, true) then "" else left })
	end
	local steps = table.clone(sum.steps)
	local last = table.remove(steps)
	return if last then change(sum, { steps = table.freeze(steps), entry = plain(last.value) }) else sum
end

function sums.equals(sum: Sum): Sum
	local value = current(sum)
	if sum.failed or sum.result or #sum.steps == 0 or not value then
		return sum
	end
	local found = total(sum.steps, value)
	if found ~= found or math.abs(found) == math.huge then
		return change(sum, { failed = true })
	end
	return change(sum, { result = tonumber(plain(found)) or found })
end

return table.freeze(sums)
