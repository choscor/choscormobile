--!strict
local ui = require("@choscormobile/ui")

type Note = { id: string, title: string, body: ui.State<string> }
type Route = { page: "note", note: Note } | { page: "about" }

local function noteKey(note: Note) return note.id end

return function()
	local notes = ui.list<<Note>>({})
	local path = ui.list<<Route>>({})

	local function newNote()
		local id = tostring(#notes.items + 1)
		notes:add({ id = id, title = `Note {id}`, body = ui.state("") })
	end

	local function noteRow(note: Note)
		return ui.Row {
			ui.Text(note.title):font("heading"),
			ui.Spacer(),
			ui.Text(`{#note.body.value} characters`):color("secondary"),
		}
			
			:onTap(function() path:add({ page = "note", note = note }) end)
	end

	local function home()
		return ui.Screen("Notes", {
			ui.List(notes.items, noteKey, noteRow),
			ui.Button("New note", newNote):padding(16),
		})
	end

	local function screen(route: Route)
		if route.page == "note" then
			return ui.Screen(route.note.title, {
				ui.TextField("Write something", route.note.body, { multiline = true }):padding(16),
			})
		else
			return ui.Screen("About", { ui.Text("A tiny notes app.") })
		end
	end

	return function()
		return ui.Navigation(path, home, screen)
	end
end
