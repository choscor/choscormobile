--!strict

local env = require("@choscormobile/env")
local task = require("@choscormobile/task")

export type Date = {
	read year: number,
	read month: number,
	read day: number,
	read hour: number,
	read minute: number,
	read second: number,
}

local dates = {}

local DAY = 86400
local MONTHS = {
	"January",
	"February",
	"March",
	"April",
	"May",
	"June",
	"July",
	"August",
	"September",
	"October",
	"November",
	"December",
}
local THANG = {}
for month = 1, 12 do
	THANG[month] = `tháng {month}`
end
local WEEKDAYS = { "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday" }
local THU = { "Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ Nhật" }
local SHORT_THU = { "T2", "T3", "T4", "T5", "T6", "T7", "CN" }

local function isVietnamese(): boolean
	return env.values.locale == "vi"
end

local function dayNumber(year: number, month: number, day: number): number
	local moved = if month <= 2 then year - 1 else year
	local era = moved // 400
	local yearOfEra = moved - era * 400
	local dayOfYear = (153 * ((month + 9) % 12) + 2) // 5 + day - 1
	return era * 146097 + yearOfEra * 365 + yearOfEra // 4 - yearOfEra // 100 + dayOfYear - 719468
end

local function fromSeconds(seconds: number): Date
	local days = seconds // DAY
	local rest = seconds - days * DAY
	local shifted = days + 719468
	local era = shifted // 146097
	local dayOfEra = shifted - era * 146097
	local yearOfEra = (dayOfEra - dayOfEra // 1460 + dayOfEra // 36524 - dayOfEra // 146096) // 365
	local dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra // 4 - yearOfEra // 100)
	local part = (5 * dayOfYear + 2) // 153
	local month = if part < 10 then part + 3 else part - 9
	return table.freeze({
		year = yearOfEra + era * 400 + (if month <= 2 then 1 else 0),
		month = month,
		day = dayOfYear - (153 * part + 2) // 5 + 1,
		hour = rest // 3600,
		minute = rest // 60 % 60,
		second = math.floor(rest % 60),
	})
end

local function toSeconds(date: Date): number
	return dayNumber(date.year, date.month, date.day) * DAY + date.hour * 3600 + date.minute * 60 + date.second
end

function dates.daysIn(year: number, month: number): number
	local following = if month == 12 then dayNumber(year + 1, 1, 1) else dayNumber(year, month + 1, 1)
	return following - dayNumber(year, month, 1)
end

local function whole(value: any, low: number, high: number, name: string): number
	if type(value) ~= "number" or value % 1 ~= 0 or value < low or value > high then
		error(`a date can't have the {name} {value}`, 4)
	end
	return value
end

function dates.date(parts: any): Date
	local year = whole(parts.year, 1, 9999, "year")
	local month = whole(parts.month, 1, 12, "month")
	return table.freeze({
		year = year,
		month = month,
		day = whole(parts.day, 1, dates.daysIn(year, month), "day"),
		hour = whole(parts.hour or 0, 0, 23, "hour"),
		minute = whole(parts.minute or 0, 0, 59, "minute"),
		second = whole(parts.second or 0, 0, 59, "second"),
	})
end

function dates.clock(): number
	local clock = env.clock
	return (clock.at + task.clock - clock.since) / 1000
end

function dates.fromClock(seconds: number): Date
	return fromSeconds(seconds + env.clock.zone * 60)
end

function dates.now(): Date
	return dates.fromClock(dates.clock())
end

function dates.weekday(date: Date): number
	return (dayNumber(date.year, date.month, date.day) + 3) % 7 + 1
end

function dates.weekdayLetters(): { string }
	return if isVietnamese() then SHORT_THU else { "M", "T", "W", "T", "F", "S", "S" }
end

function dates.add(date: Date, change: any): Date
	local months = date.year * 12 + date.month - 1 + (change.years or 0) * 12 + (change.months or 0)
	local year, month = months // 12, months % 12 + 1
	local moved: Date = {
		year = year,
		month = month,
		day = math.min(date.day, dates.daysIn(year, month)),
		hour = date.hour,
		minute = date.minute,
		second = date.second,
	}
	return fromSeconds(
		toSeconds(moved)
			+ (change.days or 0) * DAY
			+ (change.hours or 0) * 3600
			+ (change.minutes or 0) * 60
			+ (change.seconds or 0)
	)
end

function dates.between(from: Date, to: Date): number
	return toSeconds(to) - toSeconds(from)
end

local LETTERS: { [string]: (Date) -> string } = {
	yyyy = function(date)
		return string.format("%04d", date.year)
	end,
	MMMM = function(date)
		return (if isVietnamese() then THANG else MONTHS)[date.month]
	end,
	MMM = function(date)
		return if isVietnamese() then `thg {date.month}` else string.sub(MONTHS[date.month], 1, 3)
	end,
	MM = function(date)
		return string.format("%02d", date.month)
	end,
	M = function(date)
		return tostring(date.month)
	end,
	dddd = function(date)
		return (if isVietnamese() then THU else WEEKDAYS)[dates.weekday(date)]
	end,
	ddd = function(date)
		local day = dates.weekday(date)
		return if isVietnamese() then SHORT_THU[day] else string.sub(WEEKDAYS[day], 1, 3)
	end,
	dd = function(date)
		return string.format("%02d", date.day)
	end,
	d = function(date)
		return tostring(date.day)
	end,
	HH = function(date)
		return string.format("%02d", date.hour)
	end,
	h = function(date)
		return tostring((date.hour + 11) % 12 + 1)
	end,
	mm = function(date)
		return string.format("%02d", date.minute)
	end,
	ss = function(date)
		return string.format("%02d", date.second)
	end,
	a = function(date)
		local isMorning = date.hour < 12
		if isVietnamese() then
			return if isMorning then "SA" else "CH"
		end
		return if isMorning then "AM" else "PM"
	end,
}

function dates.formatDate(date: Date, pattern: string?): string
	local made = string.gsub(pattern or "d MMM yyyy", "%a+", function(letters: string): string
		local draw = LETTERS[letters]
		return if draw then draw(date) else letters
	end)
	return made
end

function dates.formatNumber(value: number, options: any): string
	local given = options or {}
	local shown = string.format(`%.{math.clamp(given.places or 0, 0, 12)}f`, math.abs(value))
	local front, back = string.match(shown, "^(%d+)(.*)$")
	local digits = front or ""
	local group, point = if isVietnamese() then "." else ",", if isVietnamese() then "," else "."
	if given.groups ~= false then
		digits = string.gsub(string.reverse(digits), "(%d%d%d)", `%1{group}`)
		digits = string.gsub(string.reverse(digits), "^%p", "")
	end
	local sign = if value < 0 and tonumber(shown) ~= 0 then "-" else ""
	return `{sign}{given.before or ""}{digits}{string.gsub(back or "", "%.", point)}{given.after or ""}`
end

return dates
