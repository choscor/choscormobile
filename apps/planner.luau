--!strict

local ui = require("@choscormobile/ui")

type Plan = { read name: string, read date: ui.Date }

local DAY = "ddd d MMM, HH:mm"

local function planRow(plan: Plan)
	return ui.Value(plan.name, ui.formatDate(plan.date, DAY))
end

return function()
	local plans = ui.saved("plans", {} :: { Plan })
	local newestFirst = ui.saved("newest first", false)
	local adding = ui.state(false)
	local clearing = ui.state(false)
	local name = ui.state("")
	local field = ui.state(false)
	local date = ui.state(ui.add(ui.now(), { days = 1 }))

	local shown = ui.computed(function()
		local sorted = table.clone(plans.value)
		table.sort(sorted, function(left, right)
			local gap = ui.between(left.date, right.date)
			return if newestFirst.value then gap < 0 else gap > 0
		end)
		return sorted
	end)

	local function save()
		if name.value == "" then
			field.value = true
			return
		end
		local longer = table.clone(plans.value)
		table.insert(longer, { name = name.value, date = date.value })
		plans.value = longer
		name.value = ""
		adding.value = false
	end

	local function form()
		return ui.Screen("New plan", {
			ui.Form({
				ui.TextField("What is it?", name):focused(field):onSubmit(save),
				ui.DatePicker(date, { time = true, minuteStep = 5, from = ui.now() }),
				ui.Button("Save", save),
			}),
		}):toolbar({
			{
				place = "leading",
				view = ui.Button("Cancel", function()
					adding.value = false
				end),
			},
		})
	end

	return function()
		local rows = {}
		for index, plan in shown.value do
			rows[index] = planRow(plan):id(index)
		end
		return ui.Screen("Plans", {
			if #rows == 0
				then ui.Notice("No plans yet", { icon = "calendar", message = "Add one with the plus button." })
				else ui.Form({
					ui.Section({ title = `Today is {ui.formatDate(ui.now(), "dddd")}` }, rows),
					ui.Disclosure("About", { ui.Text("Plans stay here after the app closes.") }),
				}),
		})
			:toolbar({
				{
					view = ui.Menu(ui.Icon("more"), {
						{
							label = if newestFirst.value then "Show soonest first" else "Show latest first",
							run = function()
								newestFirst.value = not newestFirst.value
							end,
						},
						{
							label = "Remove all",
							icon = "delete",
							role = "danger" :: ui.Role,
							disabled = #rows == 0,
							run = function()
								clearing.value = true
							end,
						},
					}),
				},
				{
					view = ui.Button(ui.Icon("add"), function()
						date.value = ui.add(ui.now(), { days = 1 })
						adding.value = true
					end),
				},
			})
			:cover(adding, form)
			:choices(clearing, {
				title = "Remove every plan?",
				actions = {
					{
						label = "Remove all",
						role = "danger" :: ui.Role,
						run = function()
							plans.value = {}
						end,
					},
				},
			})
	end
end
