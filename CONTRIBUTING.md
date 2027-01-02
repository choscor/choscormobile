# Contributing to ChoscorMobile

You can [create an issue](https://github.com/choscor/choscormobile/issues) to report a bug or to
suggest a change. ChoscorMobile does not accept external pull requests. The maintainer decides
what changes, and AI writes the code and opens the pull requests.

In a bug report, give the commit, the command you ran and its output. We especially want to hear
about a proof or test here that claims more than it shows.

## Pull requests

These rules apply to the project's own changes:

- Keep each change small enough to explain and verify alone.
- Add tests for the behavior, and never weaken a test to make it pass.
- Run `./check.sh` before every push. Its output names the file and the rule. After a change in
  `tools/check`, also run `./check.sh planted`.
- In the description, say which parts are proved and which are only tested.
- The automated checks are the required review.
- When a pull request is ready, turn on auto-merge. GitHub merges it when `gate` passes. Merge main
  into the branch only when GitHub reports a conflict.

## Source of truth

When a document and the code disagree, the code is right. Put the meaning in names, types, error
messages and tests, and the reason for a change in the commit message. `./check.sh` rejects code
comments, and every document except the README, this file, CLAUDE.md, a security file, licence
files and the Claude skills.

## Run it

```sh
git clone https://github.com/choscor/choscormobile.git
cd choscormobile
./sim.sh
```

This builds the kernel and boots it in the [QEMU](https://www.qemu.org/) emulator. The first run
offers to install what is missing. The output looks like this, shortened:

```
ChoscorMobile kernel
  ok     two processes exchange a message
  ok     calling without a capability is denied
  ...
  [kernel] stopped attacker 2: data access at 0xffffff8040200000
  ok     attack contained: ReadKernelCode
  ...
BOOT OK
```

`./sim.sh test` does the same but fails unless the system reports a good boot, so it can be
used in automation. `./sim.sh boot` is the part of it that checks the kernel, in under a minute. `./sim.sh app` boots the whole phone instead, with the home screen,
uses two apps and saves the picture in `target/app.ppm`. `./sim.sh --help` lists the rest.

`./sim.sh internet` boots with the network service and lets it talk to two networks, then boots
with the encryption in front of it and lets it read from OpenSSL's server.
`./sim.sh storage` boots with encrypted storage, kills the emulator five times while it saves, and
checks that every finished save is still there.

### Supported computers

| System | Status |
|---|---|
| Ubuntu 24.04 (x86-64, QEMU 8.2) | Tested on every pull request that can affect the boot, including a first install |
| Other Ubuntu or Debian, Fedora, Arch | Supported by the script, not tested yet |
| macOS 15 with Homebrew (Apple silicon) | Tested daily, and on main after `sim.sh`, `app.sh` or the Rust setup changes. Merging does not wait for it. The test doesn't check there how late a process wakes after the processor sleeps |
| Windows | Only inside WSL2, not tested yet |

## Check it

```sh
./check.sh
```

This runs every code check in a few seconds: no comments, only the allowed documents, no
outside crates in the kernel, formatting, lints, shell scripts, known vulnerabilities,
licences, unused dependencies and workflow safety. `./check.sh planted` breaks each rule in
a copy and fails unless the checks notice.

## Write and style apps

Apps are written in [Luau](https://luau.org/), a scripting language with types. An app
describes its screen, which redraws when the state it reads changes. This is all of
`apps/counter.luau`:

```luau
--!strict
local ui = require("@choscormobile/ui")

return function()
	local count = ui.saved("count", 0)

	return function()
		return ui.Column {
			ui.Text(`Tapped {count.value} times`):font("title"),
			ui.Button("Tap me", function() count.value += 1 end),
			count.value >= 10 and ui.Text("You like tapping."),
		}
			:gap(16)
			:padding(24)
	end
end
```

```sh
./app.sh apps/counter.luau
```

It prints an address to open in your browser. The browser shows the picture and passes on touches.
The layout, text and drawing are done by the Rust code in `ui/`.

`./app.sh --help` lists the options. Apps don't run on the simulated phone yet.
`sdk/ui.luau` has the type of everything an app can use. In `apps/`, `controls.luau` shows every
control, `notes.luau` has a list and pages, and `styles.luau` shows styling.

Controls start plain. A style is a function that gets the parts of a control and returns how
it looks. Set it on any view, and every control of that kind inside uses it, unless a closer
view sets another:

```luau
local Filled = ui.ButtonStyle(function(button)
	return button.label
		:color("background")
		:padding(12)
		:background("accent")
		:corner(12)
		:opacity(if button.pressed then 0.6 else 1)
end)

ui.Column { ui.Button("Save", save), ui.Button("Send", send) }:style(Filled)
```

Toggles, sliders, steppers, pickers, text fields, progress bars, labels, lists, sections,
screens, tabs, search fields, swipe actions, sheets and alerts work the same way. To reuse a set
of changes on any view, write a function and pass it to `:apply`. To hand your own values down to
the views inside, use `ui.key`, `:provide` and `ui.use`.

### The whole phone

```sh
./app.sh --phone
```

This opens the home screen with the phone's own apps. Tap the strip at the bottom edge to go home, pull it
up to see the running apps, and pull it sideways for the app used before this one. Up to 6 apps
run at once, and opening another closes the one unused for longest.

`./app.sh --lock` starts at the lock screen instead. The phone asks for a passcode of 6 to 23 digits,
and after 5 wrong ones it makes each further guess wait longer, from 30 seconds up to an hour.
On the kernel, a restart doesn't end the wait but starts it again in full.

`./app.sh --online` lets the apps that you allow, such as the Browser, use the real internet of this
computer, over TLS 1.3 only and through `HTTPS_PROXY` if it is set. Here, pages are drawn inside the
program itself, not locked in a process of their own as on the phone. `--authority FILE` also trusts
the certificate authority of a proxy that reads the traffic. No test may use `--online`.

The home screen is a Luau app, `system/home.luau`. A small Rust part, `shell/`, decides what is on
screen and who gets each touch:

- The bar at the top and the strip at the bottom belong to the system. An app can't draw or feel
  touches there, and the bar always names the app in front.
- Only the home screen can open and close apps, and only while it is in front itself.
- Going home needs nothing from the app. An app that crashes is closed, and so is one that
  doesn't answer for 4 seconds.
- On the kernel, the passcode opens the encrypted storage. Only the keeper, a small process in
  `keeper/`, can open and close it. For each app that starts, the shell makes a
  random ticket, which the app gives to the keeper once for a right to its own files. What an app
  keeps with `ui.saved` is there again after a restart.
- `ui.phone.pickContact()` opens Contacts in front of the app that asked, in a place of its own.
  The bar names both apps. The app that asked gets the one name and number that the person picks,
  and nothing when they cancel or leave. It can't see the list. Only the app in front can ask, and
  only the Contacts that was opened for it can answer. Contacts learns from
  `ui.phone.isPicking()` that it was opened to pick, answers with `ui.phone.finishPicking`, and
  what it saves meanwhile is dropped.
- An app can open another to pick only once after each tap in it, so that it can't hold on to a
  person who leaves.
- `ui.phone.pickPhotos` and `pickFile` work the same way with Photos, built-in number 6, and Files,
  number 7. The app that was opened to pick answers with
  `finishPicking({ name = "Cat", file = "cat.png" })`, the keeper copies that one file, and the app
  that asked gets the copy. One photo can be picked at a time.
- `ui.phone.setAlarm(seconds)` rings once, also when the app is closed by then or the phone is
  locked, and `setAlarm()` cancels it. It lights a dark screen. The home and lock screens show the app's name and a button
  that stops it. Over another app the bar shows a bell. It sounds for
  at most 10 minutes or until the power button mutes it, and stays on the screen. Each app has one alarm,
  up to 30 days ahead, and 16 apps can have one at a time. Only the app in front can set it, so an
  app that was silenced can't ring again until the person opens it. After a restart it rings at
  its time even before the passcode is typed, or at once if the phone was off by then, unless the phone
  lost its power within moments of setting it.
- `ui.phone.saveFile(name, data)` offers a file to Photos when it is a PNG or JPEG picture, and to
  Files otherwise. That app opens as it does for picking, `ui.phone.offeredFile()` gives it the
  name, and it answers with `ui.phone.finishSaving(true)` or `false`. Only after a yes does the
  keeper copy the file there, under a name that is still free. The app that saves learns only yes or
  no.
- `ui.settings.read()` gives every app the language, colors, text size, bold text, contrast, motion,
  transparency and screen time that the person chose. `ui.settings.change({ colors = "dark" })` is
  true once the home screen and every open app follow it. `ui.settings.textSizes` and `screenTimes`
  list what can be chosen, and `automatic` colors are dark from 18:00 to 6:00.
  `ui.settings.changePasscode()` locks the phone, and the lock screen asks for the old passcode and
  then for a new one. Only built-in number 8, Settings, can change anything, and only while it is
  in front. No app sees a passcode.
- `ui.settings.updateSystem(step, piece)` lets Settings, and no other app, install a new system: `start`, then
  `add` with each piece, then `finish`, and `look` until the answer isn't `working` any more.
- `ui.settings.storage()` tells Settings, and no other app, the free and total bytes of the storage,
  the system's version, and each app with its `id`, name, icon, color, `size` and `canRemove`. The size
  is what its files take, with the package of an installed app. `ui.settings.removeApp(id)` only goes
  to the home screen and asks there. The app is removed when the person says so.
- `ui.fetch(address, { method, headers, body })` loads something from the internet. It returns an
  answer with `status`, `headers` and `body`, or nothing and a reason: `notAllowed`, `noNetwork`,
  `noSuchName`, `noAnswer`, `notTrusted`, `notEncrypted`, `badRequest` or `damaged`. Only `https` works, with
  TLS 1.3, and an answer can have up to 8 MiB. `apps/reader` shows it.
- `ui.WebView(page)` shows a web page, and `ui.webPage()` makes the page that it shows. The page has
  `load(address)`, `back`, `forward`, `reload` and `stop`, and the states `address`, `title`,
  `isLoading`, `failure`, `canGoBack` and `canGoForward`. An app shows one page at a time. Frames
  stay empty, and there are no workers and no custom elements.
  A script that works too long or takes too much memory is stopped, and the page stays as it is. Scripts
  see time in whole milliseconds, a made-up phone model and no list of fonts or devices. `ui.webPage({ cookies = ui.saved("cookies", {}), stored = ui.saved("stored", {}) })` keeps
  the cookies and what sites store between runs. Servers of another site never get or set any cookie.
  The app, not the page, decides what a script may load: another site's answer is read only if its
  `Access-Control-Allow-Origin` allows it, and the page never sees `HttpOnly` cookies. A site can store
  256 KiB, and all sites together 640 KB, where the oldest goes first. A script or a style whose
  `integrity` doesn't fit is refused. A page and each of its files can have up to 4 MiB.
  `failure` can also be `unknownKind`, or `stopped` when the page needed too much memory. On the phone
  a process of its own reads and draws the page. It has no files, no network and no other app's data,
  so the app fetches what the page needs. That process starts afresh for every site, with empty memory,
  so a page that takes it over learns nothing about other sites. A form or link on another site sends a
  site's cookies only as far as their `SameSite` says, and without that word forms send none.
- Web pages can't load anything from the hosts in `web/src/trackers.rs`, links lose the tracking codes
  that are listed there, other sites only learn the host that a page came from, and every request asks
  not to be tracked with `Sec-GPC`. The list is short and written by hand, so trackers that aren't on
  it still load. `system/apps/browser` shows all of it.
- An app has no internet until the person allows it. The first `ui.fetch` of an app leads to the
  home screen, which asks. After the answer the app is open again, and it isn't asked about a second
  time. An app can only ask while it is in front, and not while it picks something for another app.
  The keeper remembers the answer in the encrypted storage and forgets it when the app is removed.
  `ui.settings.storage()` tells Settings the answer for each app in `internet`, and
  `ui.settings.allowInternet(id, isAllowed)` changes it there, at once for an open app too. Its
  `addresses` are the `v4` and `v6` address of the phone, or nil. Only Settings can read them.
- For each app that may connect, the keeper makes a random pass, which the app shows with every
  request to the encryption. Locking the phone, closing the app or taking the permission back ends the
  pass and every connection made with it. An app that starts later in the same place needs a pass of its own.
- The keeper never waits for the encryption or for the network, because strangers can reach those: it
  only wakes the encryption, which then asks the keeper for the passes.
- An app that asks for what was copied gets nothing, because the phone
  can't do that yet. `--give` works only for an app that runs alone.

`shell/tests/every_state.rs` checks these rules in every state that 2 app slots, 3 apps and 2
fingers can reach, locked or not, and with an app open to pick for another. That is a test at a small size, not a proof for all sizes. On this
computer all apps run in one process, which shows the behavior and not the isolation. `./sim.sh app`
runs the same shell and home screen on the kernel, with every app in its own process.

### Move and touch

Change a state inside `ui.animate`, and everything that follows from it moves to its new place,
size, color or opacity:

```luau
ui.Button("Show more", function()
	ui.animate("snappy", function() open.value = true end)
end)
```

`:animate(curve, value)` does the same for one view whenever `value` changes, and
`:transition("bottom")` says how a view arrives and leaves. A new change during a movement
continues from where things are.

`:transition` also takes `"blur"`, `"push"`, `"slide"`, your own values such as
`{ y = 40, opacity = 0 }`, or a different way to `enter` and `leave`. Give two views the same
`:shared` name, and the one that appears flies from the place of the one that goes. `ui.Phases`
steps through a list of looks, `ui.Keyframes` moves several numbers on their own timelines, and
`:contentTransition` animates a text or icon when its content changes. `:scrollTransition` changes
views near the ends of a scroll view.

Views take `:onTap` (also for two taps), `:onLongPress`, `:onDrag`, `:onPinch`, and
`:swipeActions` inside a list. In the browser, hold Alt while dragging to pinch with a
mirrored second finger. `apps/inbox.luau` shows them together. `:touches("first")` lets a view
hear a tap before the views inside it, and `:touches("along")` together with them.

### More parts

`apps/shapes.luau` shows drawing: shapes, your own paths, gradients, shadows, `:clip`,
`:rotation`, grids, and parts of a screen with their own theme or tint.
`:rotate3d(degrees, "y")` tilts a view around an axis, and `:transform` bends it with rows of
a matrix. `:corner("concentric")` rounds a view to fit the card around it.
`:direction("rightToLeft")` turns everything inside around, and `:flipsWithDirection()` also mirrors
a picture.

An app can also be a folder: `main.luau`, more files that it loads with
`require("./name")`, and `.png` or `.jpg` pictures that it shows with `ui.Picture("name")`. When a folder
called `shared` lies next to the app's folder, its files are copied into the app too, and load
with `require("./shared/name")`.

`ui.Text` takes words or a list that mixes words with other texts, each with its own weight,
color, underline or `:onTap`. `:lineSpacing`, `:letterSpacing`, `:truncate`, `:shrinkText`,
`:textCase` and `:evenDigits` change every text inside a view.

Sizes come from the views themselves. `:aspectRatio`, `:fixedSize` and `:layoutPriority` change
how a view shares space, `ui.Measured` builds a view from the space it gets, and `:onResize`
reports where a view ended up. `ui.scroller()` scrolls to a row or a place, `:onScroll` reports
the place, and `ui.env` holds the theme, screen size and text size. A screen that reads a value
from `ui.env` changes with it. It also holds the phone's language and the person's settings, such as
`reduceMotion`, `boldText` and `screenReader`. The engine applies less motion, solid backgrounds, bold
text and more contrast by itself. `ui.effect` runs an action again whenever a state it read changes.

`ui.saved("name", value)` is a state that comes back when the app opens again. Run an app with
`--keep FILE` to keep those values between runs. An app can save up to 1 MiB. `ui.now`,
`ui.add` and `ui.formatDate` work with dates, `ui.clock()` counts seconds with their parts, `:focused` opens the keyboard from a state, and
`apps/planner.luau` shows them with menus, choices and the date picker.

Built-in controls describe themselves to a screen reader, and `:describe` changes the words.
`:describe({ group = "Unread" })` puts a view in a group that the person can jump through,
`:language("vi")` says how to read a text, and `:screenReaderFocus` moves to a view from a state.
Add `--speak` to print what a screen reader would read. `ui.copy`, `ui.openLink`, `ui.share`,
`ui.announce` and `ui.buzz` ask the phone for something. The simulator only prints these.

An action or a task can also wait for an answer. `ui.phone.pickFile`, `saveFile`, `pickPhotos`,
`pickContact`, `clipboard` and `getPicture` return what the person chose, or nothing when they
chose nothing. `ui.RemotePicture` shows a picture from an address. The simulator never uses the
network: it answers with the files named by `--give FILE`.

`ui.texts` sends and receives SMS, and only the built-in Messages gets an answer from it.
`send(number, text)` gives the text a number, or nothing if it was refused. `state(number)` is
`waiting`, `sent`, `delivered`, `failed` or `unsure`, which means that the modem stopped before it
answered. `next()` gives a text that arrived, and `keep(key)` says that the app has it: the phone
first saves what the app saved, and only then forgets its own copy. `change()` waits until there is
something new. In the simulator, 0900 000 001 answers with the same words, 0900 000 002 doesn't
exist, and 0900 000 003 is never reached.

An app keeps files of its own with `ui.files.save(name, data)`, `read(name)`, `picture(name)` for
`ui.Picture`, `delete(name)` and `list()`. They wait for an answer too. A name has 1 to 59 bytes, a
file at most 4 MiB, and an app at most 8 MiB in all. A picture is made smaller until
it has at most 2 million pixels. `picture(name, 200)` halves it while its longer side stays at 200
pixels or more, for a grid of many. A JPEG of 12 million pixels
fits, as `apps/postcard` shows. A picture that needs too much memory gives nothing: an app has
40 MiB for opening one, less what the pictures that it still holds take, so call
`ui.phone.forgetPicture(name)` for those it no longer shows. An app that was opened to pick can read
its files but not change them. An app that runs alone on this computer forgets its
files when it ends.

`ui.Chart` draws bars, lines, areas, points, rules and rings, and reads its values to a screen
reader. `ui.Table` sorts by the column that was tapped, `ui.Canvas` draws freely with a brush,
`ui.Split` has a divider that moves, and `ui.undo` remembers how to take back an action.

`:draggable` lets a view be carried after a long press, and `:dropTarget` receives it inside the
same app. With a screen reader, a double tap picks up and another one drops. `ui.RichText` reads
`**bold**`, `*slanted*`, `~~struck~~`, `` `code` `` and `[links](address)`, and turns addresses and phone
numbers into links. `:findBar(ui.finder())` finds words in every `ui.RichText` inside it.
`:relativeFrame` gives a view a share of the nearest `:container()`, or of the screen.

An app's folder can have a `previews.luau` that returns functions by name, each returning a view.
`./app.sh APP --preview NAME` shows that view without the app. `:shortcut("ctrl+s", action)` and
`:onKey` hear a keyboard when nobody is typing in a field. Tab and shift+tab move a ring between
buttons, fields and sliders, the space bar or return presses, and left and right change a slider.
`:focusable(false)` leaves a view out, and `:focusable(state)` says when the ring is on it and can
move it there.

`ui.Pages` turns pages sideways, `:snaps` makes any scroll view stop at pages or views, and
`:pinned` keeps a header at the top of one. A sheet follows the finger, closes when it is
pulled down, and can rest at several `sizes`. `:keyboard`, `:submitLabel` and `:capitals` fit
the keyboard to a text field. `:contentType("email")` chooses all of that from what belongs in the
field, and `:autocorrect(false)` keeps Telex out of it.

Lists take `:selection` for one or many chosen rows, and rows take `:badge` and `:row`.
`:scroll({ start = "bottom" })` suits a chat, `:bar` keeps a view at the top or bottom,
`:popover` opens a small panel beside a view, `:redacted` hides words that are not ready, and
`ui.FitFirst` shows the first view that fits.

Hold a word in a text field to cut, copy or paste it. `:selectable` allows copying from other
text. Lists take `:onMove` to reorder rows after a long press. `ui.Flow` wraps views like words,
`ui.Letters` changes a text letter by letter, `ui.render` turns a view into a picture,
`ui.Arrange` places them where a function says, and `:report` passes values to the views outside.

`:blur`, `:saturation`, `:mask` and `:blend` change how a view is drawn, and
`:background({ material = "thin" })` shows what is behind it, out of focus.

Screens keep clear of the camera cut-out and the rounded corners, while backgrounds and scrolled
rows still reach the edge. `:ignoreSafeArea` fills the edge with the whole view, and
`:safeAreaInset` keeps a bar in view while the content scrolls behind it.

`:systemBars("dark")` makes the clock line and the home strip black while the view is on screen, for
photos and video. An app can't hide them. Without them it could draw a lock screen of its own and
collect the passcode. An app never has to avoid a camera cut-out or the home gesture, because its area
ends where the two bars begin.

The keyboard writes Vietnamese with Telex after a press on its `EN` key.

### Widgets

`ui.widget` describes what an app shows on the home screen. Call it while the app starts:

```luau
ui.widget("next", {
	title = "Next walk",
	about = "When the dog goes out",
	sizes = { "small", "medium" },
	views = function(size)
		return {
			{ at = ui.now(), view = NextWalk({ size = size }), link = "walks/1" },
			{ at = later, view = NextWalk({ size = size, rests = true }) },
		}
	end,
})
```

`views` returns one view, or entries that each start at a time, rounded down to the minute. It runs
again one second after a state it read has changed, and when the app leaves the front.

No app code runs on the home screen. The app's own process turns the views into bytes, and the home
screen's `home.Widget(name)` draws them inside its own frame. It removes touches and movement, and
refuses scroll views, text fields, pictures, views nested deeper than 24, and anything past these
limits for one entry: 200 views, 8 KiB of words, 500 steps in paths, 16 shadows or gradients, and 5
blurs, masks or other effects. An app can have 16 widgets with 32 entries for each size, 64 KiB for a
widget and 256 KiB together.

`ui.liveCard` shows what is going on right now, such as a timer. Its `views` gets `"compact"` or
`"expanded"` and returns a view, `{ view = view, ends = date }` when it should leave by itself at that
time, or `nil` while there is nothing to show. An app can have two, of 64 KiB together. `ui.quickControl` is a switch or a button that the system draws itself from a title and an
icon. `run` is what it does, and `on` says whether it is on. `ui.onLink` gets the link of a widget that
was tapped.

`./app.sh apps/walks.luau --widgets` shows an app's widgets and live cards on this computer. Each
`--tap` goes to the app first. `package/src/widget.rs` has the format and
`apphost/tests/widgets.rs` attacks it. The limits are tested, not proved.

The phone keeps the widgets that an app described last and shows the ones that the person placed on the
second page of the home screen, 12 at most. An app that hasn't been opened since it was installed offers
none. Small, medium and large widgets can be placed, and a tap opens the app at the link of the entry
on show. Live cards of the three apps that
showed something last appear on the home screen, and in the compact size on the lock screen and above
other apps, so anyone who holds the locked phone can read them. A card stays when its app closes, until
the app takes it back, the person hides it, its time ends or the phone restarts. The phone doesn't show
quick controls yet. `catalog/src/board.rs` and `live.rs` have the rules.

### Wait and limits

Any action can pause with `ui.wait(seconds)` without stopping the screen. `:task` runs an
action for as long as its view is there, and `:refreshable` runs one when a list is pulled
down.

An app can use up to 64 MiB of memory and a limited number of steps for each touch. It is
stopped when it goes over either limit. Both limits are tested, not proved.

### How apps reach the phone

An app's package holds its source, its pictures and a few words about it, and nothing else. Each app compiles its
source in its own process, so a hostile source that breaks the compiler gains no more than the
app's own rights. The phone never loads bytecode from a package, because the engine trusts
bytecode. The `@choscormobile` modules are part of the system and are compiled when it is built.

`./app.sh FOLDER --pack FILE` writes a package. It is a list of entries in name order, each with
the length and bytes of its name, then the length and bytes of its contents. Lengths are 4 bytes,
smallest first. The names are:

| Entry | Contents |
|---|---|
| `about:color` | The color behind the icon, as `#RRGGBB` |
| `about:icon` | The name of one of the system's icons |
| `about:name` | The app's name, 1 to 24 characters |
| `about:name:vi` | Its name in Vietnamese, if it has one |
| `about:version` | A whole number, left out for version 1 |
| `source:app` | The main file |
| `source:app/NAME` | Another file that the app loads |
| `picture:NAME` | A PNG or JPEG picture |

The first three `about:` entries come together or not at all. The system reads only the `about:`
entries, without looking at the rest of the package. They come from `about.toml` in the app's
folder:

```toml
name = "Notes"
vietnamese = "Ghi chú"
icon = "edit"
color = "#C98A12"
version = 2
```

Anything else is refused, and so is an entry that is out of order or there twice. A package can
hold 1 MiB of source, with at most 256 KiB in one file. The compiler gets 8 MiB of memory, a
limited amount of work and 250 levels of nesting for each file. These limits are tested, not
proved, and the time they leave was measured only on a computer.

### Installing apps

```sh
./app.sh --new-key ~/maker.key
./app.sh apps/tally --pack tally.pack --key ~/maker.key
./app.sh --deliver tally.pack
DELIVER=tally.pack ./sim.sh
```

The first line makes a secret key, once. The third line hands the package to the phone in the browser,
the fourth one to the simulated phone. The home screen then asks whether to install it. Hold an installed app to remove it.
There is no store yet, so the person has to know where a file comes from.

### Signed apps

The phone installs only packages that their maker signed. A signed file starts with `CHOSAPP1`, the
maker's public key of 32 bytes and a signature of 7,856 bytes over everything that follows. The phone
checks the signature before it reads any entry. Apps that are built into the system aren't signed.

- An update needs the same key and the same name as the installed app, and a higher `version`. It
  keeps the app's data. Another maker can't update the app, and can't install one with a name that looks like it.
- A signature shows that two files come from the same maker. It doesn't show who that is, or that the
  app is harmless. The first time, the phone has nothing to compare with.
- An update is saved beside the old package, and then one write to the list of apps switches to it. A
  power cut or a disk error between any two steps leaves the old app or the new one, with its data.
- Removing an app also forgets its maker and its version.
- The key file isn't encrypted. Whoever has it can update your apps, and without it nobody can. There is
  no way yet to change a key or to take one back. `--new-key` makes the file readable only by you, never
  replaces a file, and refuses a folder in a git repository. `--sign FILE --key KEY` signs a packed app
  later, so the key can stay on another computer.

`signature/` holds the signature: SLH-DSA-SHA2-128s from the standard FIPS 205. We wrote it ourselves
because it needs nothing but SHA-256, is small enough to read, and is expected to hold against quantum
computers too. Its keys match an example that NIST published, and its signatures match another program's.
It is tested, not proved, and nobody outside has reviewed it. Signing doesn't hide the key from a
program that measures time on the same computer.

- Only the home screen can ask to install or remove, and only the keeper does it.
- The keeper reads only the `about:` entries. The rest of a package stays closed until the app's
  own process opens it, so a broken or hostile package stops only that app.
- Each app gets a number that is never used again. Its package and its files belong to that
  number, so an app installed later can't find what an earlier one left. Removing an app deletes
  both.
- A name that looks like the name of another app is refused, in English and Vietnamese: `N0tes`
  counts as `Notes`. Names use Latin and Vietnamese letters, digits and some punctuation. This
  stops simple look-alikes, not every misleading name, and icons aren't compared.
- 48 apps can be installed. The list and the packages are encrypted with everything else, so the
  phone knows only the built-in apps until the passcode is typed.

All of this is tested, not proved.

## Measure it

```sh
./sim.sh measure
```

This reports the kernel's size and boot speed, and saves the numbers to
`target/metrics.tsv` together with the commit and the board.

| Result | Use it to |
|---|---|
| Lines of code (without blank lines), image size, memory, boot instructions | Compare versions. They repeat exactly with the same code, Rust and QEMU versions |
| Boot time in microseconds | Compare runs on the same computer. It says nothing about a phone |

If a repeatable number changed since your last run, the change is shown beside it. There
are no limits: `measure` fails only if the system doesn't boot or report. Battery use, heat and
processor cycles can only be measured on a real phone.

Boot instructions are counted with QEMU's `-icount shift=0`, which moves the emulated clock
forward 1 ns per instruction, so the kernel's nanoseconds are instructions in that run.

To add a timing, print this line from the kernel, in whole nanoseconds. `measure` picks it
up without changes, and also reports it in instructions:

```
METRIC message_round_trip_ns median=900 p99=1200 max=4000 samples=10000
```

## What the simulator shows, and what it doesn't

QEMU's `virt` board is a generic ARM64 computer, not a model of any phone.

It can show that processes are isolated from each other and from the kernel on an emulated ARM64
processor. Later it can also stand in for a display, touch input, storage and a network.

It can't show that the system runs on a real phone. It has no cellular modem (SMS goes to a
simulated network), Wi-Fi or
Bluetooth chip, phone bootloader or phone drivers. Its speed and battery use say nothing about real
hardware.

The first 64 MiB of simulated memory start filled with junk instead of zeros, because a real
phone's memory isn't cleared either. Code that forgets to clear its memory fails here too.

## Starting only our own system

The emulator doesn't start the kernel. It starts `loader/`, a small program that copies the system out of
flash memory, checks its signature, and only then jumps to it. A system that is missing, unsigned,
changed, too large or signed by someone else is never started. The flash memory has room for two copies of
the system. When neither can be used, the loader says why and turns the phone off.

- `sim.sh` makes a secret key in `target/` the first time and signs each system it builds. The public
  half is built into the loader. So each computer trusts only what it built itself, and there is no key
  for a real release yet.
- The signature is the same kind that apps have, for a different purpose, so neither counts as the other.
- This is groundwork for secure boot, not secure boot. Nothing checks the loader itself. On a phone, its
  chip has to do that, and not every phone lets us put our own key there.
- The loader reads from the firmware's description which memory the phone has and which parts are taken. It
  puts the system at the first free 232 MiB, and the kernel runs from wherever it lands.
- The loader has the image format that phones use for an ARM64 kernel, and runs at any address that is a
  multiple of 4 KiB. It checks its own copy of the system, not the one in flash memory.
- Each system carries a number, its age, that the signature covers. The loader refuses a system that is
  older than the newest one that ran, so nobody can bring back an old fault by starting an old system.
  Raise `SYSTEM_AGE` in `sim.sh` by one when older systems must no longer start.
- The newest age is kept in the emulator's flash memory, which stands in for the one-way fuses or the
  protected counter of a phone. The loader only ever clears bits there, up to 2,048 in all, so a power cut
  can't lower the age. The kernel gives no process access to it. Whoever can change
  `target/flash` can still lower it. The simulator makes a new flash memory for each new phone.
- Each system also carries a version, which the signature covers too. The loader starts the copy with the
  higher version. A copy that hasn't worked yet is on trial: the loader counts each start before it
  happens, and after 3 it prefers the other copy. If the preferred copy is damaged, it takes the other.
- A copy counts as working once the right passcode has opened the storage, because that takes the screen,
  the touches, the disk and the services in between. Until then nothing new is saved, so the old system can still
  read everything. Then the keeper starts `updater/`, which writes the mark.
- The age counts from the next start of a copy that works, not during its trial. So a new system that
  fails doesn't lock out the old one. Once it works and has a higher age, the old one is refused for good.
- The marks only decide which copy goes first. A whole, signed and new enough copy is never refused because
  of its marks, whatever anyone wrote there.
- The updater reaches one page of the flash memory, the one with the marks of the running copy. A hostile updater could erase those marks, which starts a new trial, or use up the tries, which
  starts the other copy if that one is signed and new enough. It reaches neither the copies nor the age.
- Settings fetches an update over HTTPS in pieces of at most 1 MiB. `CHOSCORMOBILE_UPDATES`, set while building,
  says from where: `version` holds the newest version and its number of pieces, such as `7 10`, and
  `system-7-1` up to `system-7-10` are the signed system cut into pieces. Without that address Settings has no
  page for updates, and there is no server for a real release yet.
- A process of its own, `updater/src/installer.rs`, writes the pieces over the copy that isn't running and reads each
  back. It is stopped until Settings starts it. The kernel gives it the other copy and its marks, never
  the running copy, its marks or the age. Settings only hands over bytes, and the signature decides.
- The installer refuses a system that isn't newer, has a lower age or is too large before it changes anything.
  It erases the first word of the old copy first, and writes that of the new one last, when everything has arrived
  and the signature fits. Until then the loader sees an empty place. The phone has no second copy meanwhile.
- Nothing restarts a phone whose new system hangs or stops. The person turns it off and on again.
- What the loader leaves out of the check: the files that the emulator hands to the kernel, and the
  device tree, which describes the hardware.

## The kernel

The kernel is a microkernel. It handles memory, processes, messages between them, and time.
Drivers and services are ordinary processes, and so is the serial console.

- A process can use only what it was given. Each right is a capability in the process's
  own table, and processes name rights by position in that table.
- Each process has its own address space, an amount of memory that it is guaranteed, and a most
  that it may use. What lies between comes from one shared pool, so an app can grow to 64 MiB in
  the simulator but can never take what another process is guaranteed. Memory is cleared before it
  is handed out. No memory is ever both writable and executable.
- Messages are four 64-bit words. A caller waits for its reply, and the kernel switches
  straight to the receiver.
- A message can carry a right. The receiver gets a copy in a free slot, and the sender must
  hold the right itself. A service can create new rights to call it, each with its own
  badge, so it knows which client is calling.
- A supervisor can wait until a process stops and restart it from its original image, with
  its original rights and empty memory. Callers of a stopped process get an error instead of
  waiting forever.
- A supervisor can also stop a process that is still running, even one that never pauses. It
  gets a notice when a process it watches stops, and chooses the number that a process starts
  with. Memory that a process shares can be set to be cleared each time it starts.
- Every 10 ms another process gets a turn, so one that never stops can't freeze the rest.
- The shell freezes an app 10 seconds after the person left it, so that it can't use the battery. It
  stays in memory, and goes on when the person returns or the shell has news for it, for another 10
  seconds. The kernel offers this only to the process that may also stop the app.
- The kernel uses up to 8 processor cores. Only one core at a time is in the kernel: the others wait
  for one lock, in the order they came. So the kernel's rules and their proofs are the same as on one
  core. In the emulator with 2 cores, the longest wait was under 2 ms. Finer locks
  would allow more at once, but each would need new proofs, and a microkernel spends little time
  in the kernel.
- The most urgent processes run, one on each core. When a process becomes ready, a resting core
  gets it, or else the core with the least urgent work, if that is less urgent.
- Before a core stops a process that runs on another core, it calls that core into the kernel and
  waits until it no longer uses the memory of that process. A core also leaves that memory while it
  rests or waits for the lock.
- Processors guess what a program does next, and a hostile app can train those guesses to learn what the
  kernel knows. On processors where Arm asks for it, the kernel replaces or clears the history of guesses
  each time it is entered. It also limits the positions that a process names before it looks them up,
  in a way that a wrong guess can't skip. On a processor where apps could read the kernel's memory, or
  that is not on the list in `kcore/src/guessing.rs`, the kernel refuses to start. Cortex-A53 and A55 need
  none of this. Cortex-A57, A72, A73 and A75, and Qualcomm's own versions of them, are refused for now.
- The feature `hide` of the kernel gives it its own page tables, for processors where apps could read its
  memory by wrong guesses. While a process runs, only the 8 KiB of code that enter and leave
  the kernel are mapped. The choice is made when the kernel is built for a phone, so other phones don't
  pay for it. No phone uses it yet: Cortex-A75 also needs help from its firmware, which the kernel doesn't
  ask for yet, so it is still refused.
- Each process is quiet or swift. The screen and the apps are swift and move to an idle fast core. Drivers,
  storage and the network are quiet and start on a slow core when one is idle, but stay on the fast core
  of a program that waits for their answer. A core is slow when the phone's description gives it under 60%
  of the fastest one's strength. Without such numbers all cores count as equal. `./sim.sh cores` shows which work
  ran where. Real speed, heat and battery use on such cores can't be seen in the emulator, and a quiet process that
  works for long on a fast core isn't moved.
- Devices interrupt the first core only. The kernel learns from the
  firmware's description of the phone which cores it has, how to call the firmware, and whether its
  interrupt controller is version 2 or 3. A core on which the kernel can't protect itself is left off,
  but if the first core is like that, nothing starts.
- After a device interrupts, the kernel doesn't listen to it until its driver waits again. So a device
  that never stops interrupting can't keep other devices from being heard.
- A process can wait for a message until a deadline. When a core has no work, it
  sleeps until the next deadline, without a periodic tick.
- Two processes can share memory, but only a region, address and access fixed when the kernel
  is built. Shared memory is never executable and starts empty. It keeps its contents when
  one of the processes restarts, and a writer can change it while the other reads, so the
  reader must check what it copies.
- Processes that run the same program share one copy of its code and constants, which nobody can
  write to. An app that breaks out of the Luau engine could still try to learn from the
  processor's caches which shared code another app just ran. Everything that changes is private.
- A display process owns the simulator's screen. It copies the parts of an app's drawing that
  the app asks to show, and refuses areas outside the screen. The kernel sets the screen up
  once at boot, because that interface could otherwise reach all memory.
- A touch process reads the simulator's touch screen and passes on which finger went down,
  moved or lifted, where and when. The device writes directly to memory, so the kernel alone
  chooses the addresses it writes to. The touch process can't see or change them.
- A button process owns the simulator's power button, tells another process about each press,
  and counts the presses until they are collected.
- The screen goes dark when the button is pressed, or after 30 seconds without a touch, or the
  15 seconds to 5 minutes that the person chose, even while someone reads. That locks the phone if
  it has a passcode, and only the button or an alarm lights the screen again. Touches in the dark do
  nothing. The screen stays black until the home screen has drawn the
  lock with the right time, so if the home screen can't start, the phone stays dark.
- The display can go dark and refuses drawings until it is turned on again. In the simulator that
  only makes the picture black.
- A disk driver reads and writes the simulator's disk in blocks of 4 KiB, up to eight at once.
  The kernel chooses which memory the disk may touch, and the driver can't change that or see
  the data that passes through. The disk stops before its driver is stopped or restarted.
- A speaker process plays two built-in sounds on the simulator's sound device: an alarm that repeats
  until it is silenced, and a short one for messages. It makes them itself from a list of notes, and
  nobody can play anything else. The kernel chooses which memory the device may touch. The device is
  off while nothing plays. Only the shell may ask it to play, and it plays
  the alarm, and the short sound when a text arrives while no alarm sounds. If the speaker process
  stops, the shell starts it again for the next sound, or at once while an alarm sounds, up to 10
  times for each alarm.
- A network driver passes whole packets between the simulator's network card and one process, which
  reads received packets and writes packets to send in two shared buffers of 16 KiB. The driver sees
  only the length of a packet, not what is in it. The kernel chooses which memory the card may touch and
  caps the length of each packet. A card that returns a buffer it never got stops the driver, and
  restarting the driver resets the card. On the phone only the network service may
  call the driver. In the simulator the card
  reaches only the emulator itself, not your computer's network.
  The kernel writes the length of each packet before it lets the card see the packet, because a
  card that is still busy with the last one may look at any time.
- A service can give a right to a process that asks it, in its answer. A request can't carry a
  right, so nobody can fill a service's table of rights.
- A process can notify another without waiting for it, if it may send to it. A notice carries
  no data.
- A service can sleep until a notice or a deadline and still answer its caller afterwards.
- A caller can stop waiting at a deadline. The service then has nobody to answer, and its late answer
  is refused. The shell gives the speaker 2 seconds, and apps, the text service and the services for
  the network wait 5 to 15 seconds for each other. The shell gives the display, the touch screen and
  the power button 3 seconds, and the store gives the disk 12. Calls to the store still wait without
  end.
- Notices and callers take turns. After a service heard a notice, a caller that waits goes first, so
  a process that notifies without end can't keep callers from being answered.
- The most urgent process that can run always runs, and equals take turns of 10 ms. Each process
  gets its urgency when the kernel is built, and apps get the lowest. A service doesn't take on
  the urgency of its callers, so call only processes that are at least as urgent as the caller.
- In each 100 ms, a process that is more urgent than apps may use 50 ms at its urgency, and all of them
  together 80 ms. Whoever uses more takes turns with the apps until the next 100 ms begin. So a broken
  or hostile driver that never stops makes the phone slower, but can't freeze it. It can still drain
  the battery, because nothing stops it.
- Any process can ask for the date and time. The kernel reads the board's clock once at boot, to
  the second, and counts on from there. Nothing can set that clock yet.
- `DELIVER=file ./sim.sh` hands one file from your computer to the simulated phone at boot. The
  kernel chooses where its bytes go and never looks at them, and refuses a file that is too large.
  One process can read it. With apps, that is the keeper and the limit is 1 MiB. A real phone
  has nothing like it yet.
- Any process can ask for random numbers. The kernel derives them with ChaCha20 from a seed
  that the emulator or boot loader provides, and erases the seed. Without one, it refuses.
- Processes can use floating point. Their registers are saved and cleared like all others.

Not built yet: taking back a right that was passed on, and protection against speculative execution attacks such as Spectre.

### What a hostile driver can do

Each driver is a process with rights to its own device and nothing else. When one stops or doesn't
answer, it is started again. After the first time, the display, touch and button drivers wait
longer each time, up to 16 seconds. A driver that lies can't be noticed, so this is what each one
could do:

| Driver | The phone survives it? | What a hostile one can do |
|---|---|---|
| Speaker | Yes | Stay silent or make noise |
| Network card | Yes | Cut the connection, and see and change what is sent. Apps' connections are encrypted |
| Power button | Partly | Turn the screen on and off and lock the phone, which makes it hard to use. It can't unlock |
| Disk | Partly | Lose or destroy everything that is saved, and put back an older copy. It can't read it, and the store notices changed data |
| Display | No, it has to be trusted | See everything on the screen, and show something else |
| Touch screen | No, it has to be trusted | See the passcode as it is typed, and touch anything in the person's place |

On a real phone, this holds only if the hardware limits what memory each device can reach.

## Encrypted storage

Apps save whole files through a store process. It encrypts them and writes them to the disk
through the disk driver. An app reaches only its own files, because the right it holds names the
app, and it can't change that name.

- **Power cuts.** A save never overwrites anything still in use. It writes new blocks, then one
  record that points to them, so a cut leaves the old file or the new one.
- **Damage and tampering.** Every block is authenticated by the record that points to it. A
  changed, swapped or outdated block gives an error instead of wrong data, and damage in one app's
  files doesn't affect the other apps.
- **Keys.** Argon2id turns the passcode into a key, using 19 MiB of memory per try to make guessing
  slower. That key unlocks a random main key, which encrypts a table with one random key per app.
  Files and their names are encrypted with the app's key, using XChaCha20-Poly1305.
- **Wrong tries.** Each try of a passcode is counted on the disk before it is checked, and the right
  passcode clears the count. The process with the manager right can read it while the store is
  locked, so that a wait after wrong tries can outlast a restart. The store itself makes nobody wait.
- **Settings.** The language, colors and other settings are stored next to that count without
  encryption, because the lock screen needs them before the passcode is typed. Only the process with
  the manager right can read or change them there.
- **Alarms.** The time of each alarm and the number of its app are stored there too, so that an alarm
  rings after a restart before the passcode is typed.
- **While locked.** One process can hold the right to leave short messages, at most 256 of them, for
  texts that arrive on a locked phone. They get a place of their own at the end of the disk. The store
  encrypts each with a key that it replaces afterwards, so what is saved can't be read again before
  the passcode is typed. After a restart it takes none until the passcode has been typed. No
  process has this right yet.
- **Wear.** Writes move across the whole disk, and the record moves through 32 places. Saving a
  small file writes four blocks of 4 KiB. The count of wrong tries stays in two places.

What it doesn't protect against:

- A weak passcode. The simulator has no security chip, so someone with a copy of the disk can guess
  as fast as their computers allow. A six-digit code falls quickly. A phone has to add a key that
  never leaves its hardware.
- Resetting the count of wrong tries, or reading and changing the settings and alarms. Anyone who can
  write to the disk can change them.
- Putting back an older copy of the whole disk. Noticing that needs a counter in hardware.
- Recovering deleted data. Old encrypted blocks stay until they are written over, and anyone with
  the passcode could still read them. Flash storage may also keep copies that no software can
  reach, including the lock for an old passcode.
- Someone who controls the phone while it is unlocked, or changes the system before the passcode
  is typed. That needs secure boot, which
  [starting only our own system](#starting-only-our-own-system) prepares.
- Seeing how much is stored and when it changes.

## Tested and proved

This runs the tests, the simulator and every proof, and then lists what is proved, tested,
assumed or missing. It needs 64-bit Intel or AMD Linux, and the first line installs the proof
tools:

```sh
./prove.sh
.claude/skills/proof-status/scripts/evidence.sh all
```

| Layer | Command | What it covers |
|---|---|---|
| Boot test | `./sim.sh test` | The real kernel in the emulator: messages, a file handed over at boot, one that is too large, refused requests, attacks, quotas, passing rights, shared memory, a picture on the screen, two fingers on the touch screen, the power button, the notes of both sounds as the device plays them, a disk, stopping a busy process, restarting a crashed process, deadlines, that a message and its answer take at most 3,000 instructions on one core, and that no process sees another's registers or memory |
| Fixed permissions | `./check.sh`, and every build of the kernel | The list of processes compiled into each kernel, so the build fails when it breaks a rule. No two apps share memory, call each other or look the same to a service, and no app holds a device or can stop a process or turn the phone off. The services that read what strangers send are no more urgent than apps. Nobody receives another's messages, sees shared memory that wasn't cleared at boot, or can change where a device writes, and everything that is guaranteed fits the memory together. It covers the rights that processes start with, not those that a service gives out later |
| Signed system | `cargo test --release -p choscormobile-startup -p choscormobile-slots --target <your computer>`, and `./sim.sh boot` | A change in any tried byte, another signer, and a file that is too short or too long are refused, and so is an older system. The counter reaches every age, never goes back, and a cut at any write leaves an age between the old and the new one. In the emulator, seven wrong systems don't start, and the right one does in every other test. It is tested, not proved |
| Two copies of the system | `./prove.sh` (Kani), `cargo test --release -p choscormobile-slots --test every_order --target <your computer>`, `./sim.sh boot` and `./sim.sh app` | Proved for every version and everything that can stand in the marks: the loader looks at both copies, a copy that failed never goes before one that may work, and otherwise the newer goes first. Counting a try never makes a copy count as working. Tested in every order of starts, power cuts while a try or a mark is written, new copies and damage, for five systems of which two never work: a whole copy that is new enough always starts, an older age never comes back, and a good copy that may work is reached after at most 3 failed starts. In the emulator, a new system that fails three times gives way to the old one, one that works locks the old one out, and the phone counts as working after the passcode, not before. Writing to the flash chip itself is only tested |
| Installing an update | `cargo test --release -p choscormobile-startup --test install --target <your computer>`, `./sim.sh app`, and as part of `./sim.sh test`, with OpenSSL | A power cut at every step of an installation, with a write or erase cut in half, leaves the old copy, no copy or the whole new one with fresh marks. An update that isn't newer, has a lower age or is too large changes nothing, one that is changed, cut, longer or signed by someone else never gets its first word, and a word that the chip doesn't take is noticed. In the emulator, Settings fetches a newer system from OpenSSL's server, the phone starts it on trial and keeps it, and goes on with the old one after a changed piece. An app other than Settings can't start an installation. It is tested, not proved. Cutting the power of the whole phone while it installs isn't tested |
| Random attacks | `./sim.sh storm`, 40 boots every night and 1 for each change to what boots | Six programs make random kernel calls, with random rights, addresses and deadlines, and give memory back and check that what they get is empty and what they keep is unchanged, while a watcher stops and restarts them, 5,000 rounds for each boot, once on one core, once on four, and once on two slow and two fast ones. The kernel is built with its own checks on, so after every call it tests all its messaging rules, and that stopped programs keep no memory or deadline. `STORM_SEED` repeats the same random choices, but the timing can differ slightly, and on four cores it always differs. That an urgent program never waits for a whole turn is checked on one core only, because on four the emulator's own threads wait for this computer |
| Long use | `./sim.sh long` and `LONG_CORES=2 ./sim.sh long`, each for three hours every night | The whole phone in the emulator, used again and again: six apps open, a seventh stops at once, and the button turns the screen off and on. Every screen has to appear, the first app has to count every tap, and no part of the phone may keep more rights, get more than 10% slower, or take more than 10% and two pages more memory in the second half than in the first. A slower leak goes unnoticed. The kernel is built with a counter that prints this at each press of the button. On 2 cores the time depends on what else the computer does, so there the test prints the time for each round but doesn't check it. It installs one app once, and doesn't restart the phone |
| Days of use | `LONG_PARTS=15 LONG_PART=1 ./sim.sh long`, then the same with `LONG_PART=2` and so on, every Saturday for 75 hours | The test of the row above for three days on 2 cores, with one phone that is never restarted. GitHub stops a job after 6 hours, so each part saves the running phone with its memory, and the next part goes on with it. The phone stands still between two parts, and its clock then jumps. The emulator can't save a speaker, so this phone has none. Any part fails as soon as a screen doesn't appear, and growth is judged over all parts at the end |
| App test | `./sim.sh app`, and at the end of `./sim.sh test` | The home screen, the shell, the store and two apps as separate processes of the real kernel in the emulator: the first app keeps its state while the other is open and while the phone is locked. After a restart a wrong passcode opens nothing, and with the right one the app finds what it saved. After 5 wrong ones, a restart doesn't end the wait, so even the right passcode opens nothing. Below the clock the phone's screen has exactly the same pixels as the picture drawn on this computer |
| Installing apps | `./sim.sh app`, and as part of `./sim.sh test` | On the real kernel in the emulator: a delivered app is installed after the person agrees, keeps its data after a restart and an update, and is removed. An update from another maker is refused. Installed again, it gets a new number and no old data. A damaged file is refused, and a package that was cut off after its first entries stops only its own app and can be removed. It doesn't cover a power cut (see the next row), and doesn't look at the disk to see that the files of a removed app are gone |
| Power cuts while apps change | `cargo test --release -p choscormobile-catalog --test every_cut --target <your computer>` | The steps that the phone uses to install, update and remove an app, on a simulated disk. In every order of four changes with two apps, each step is cut, refused, or done but reported as failed. The list always names apps that are there, data stays with its app, and a second try finishes. It counts a single save as all or nothing, which the storage tests check |
| New texts | `cargo test --release -p choscormobile-shell --test new_texts --test latest --test chime --target <your computer>` | How the home and lock screens count new texts, that only Messages in front clears the count, and that the screens learn the number alone. The phone forgets the count when it restarts, except for texts that Messages hasn't taken. A service that announces texts without end is heard at most once a second and sounds at most once in 5 seconds, so it can't keep the screen dark |
| Alarms | `cargo test --release -p choscormobile-shell --test alarms --test ringer --target <your computer>`, and `./sim.sh app` | Who can set and silence an alarm, that it rings on time and once, and that its sound ends after 10 minutes. On the real kernel in the emulator, a timer of one minute in Clock lights the dark phone, sounds until the power button mutes it, stays on the lock screen and is stopped there. Another timer rings at its time after a restart, before the passcode is typed, and once it is stopped it doesn't ring after the next restart. That an alarm rings at once when the phone was off at its time is tested only on this computer. In a further test, the kernel stops the speaker process 0.3 seconds into the alarm, and the alarm has to be heard all the same. No test checks that Stop ends a sound that wasn't muted, or covers a speaker that still runs but whose device no longer answers: that one stays silent. They don't cover a wait of more than a minute on the kernel |
| Settings | `cargo test --release -p choscormobile-shell --test preferences --target <your computer>`, and the phone test of the row below | Every choice comes back from its saved form, and only Settings in front can change one. On this computer the home screen and open apps follow a change at once, another app changes nothing, a new passcode needs the old one, only Settings learns which apps are installed, and an app it wants to remove stays until the person agrees. On the kernel, `./sim.sh app` checks that an app other than Settings is refused. There, dark colors and Vietnamese change Settings and the home screen at once and are still there after a restart. The other settings, a new passcode, and removing an app from Settings have no test on the kernel |
| Widgets | `cargo test --release -p choscormobile-catalog --test board --target <your computer>`, and the phone test of the row below | What the phone keeps about widgets comes back from its saved form, damaged forms are refused, and a removed app takes its widgets along. On this computer a widget follows its app and the time, opens its app at its link, and no other app can place, remove or open one. On the kernel, `./sim.sh app` places one of Calendar, finds it after a restart with exactly the pixels drawn on this computer, sees only the lock while the phone is locked, and opens Calendar with a tap. Links, several widgets and the change at a later time have no test on the kernel |
| Live cards | `cargo test --release -p choscormobile-catalog --test live --target <your computer>`, and the phone test of the row below | Which cards are shown and in which order, and that damaged forms are refused. On this computer a card appears at home, above another app and on the lock screen, leaves when the app, the person or its end says so, and a tap on it while the phone is locked opens nothing. On the kernel, `./sim.sh app` checks that a timer in Clock puts something on the lock screen, but not what it says |
| Files and picking them | `cargo test --release -p choscormobile-apphost --test phone --target <your computer>` | On this computer: each app reaches only its own files, an app installed later finds none of a removed one, an app gets only the photo or file that the person picks, and a file is saved into Photos or Files only after a yes, without replacing another. On the kernel, `./sim.sh app` checks that the file of an installed app is there after a restart. An app also saves a photo of 12 million pixels in Photos there, gets it back when it is chosen, and Photos shows it. Files has no such test on the kernel |
| Picking a contact | `./sim.sh app`, and as part of `./sim.sh test` | On the real kernel in the emulator: a contact is typed in, Messages asks for one, and after a tap in Contacts both screens have exactly the pixels drawn on this computer. When the person asks again and leaves, Messages gets nothing. Cancelling and a Contacts that crashes are tested only on this computer |
| Texting | `./sim.sh app`, and as part of `./sim.sh test` | On the real kernel in the emulator: two texts typed in Messages reach a number that answers, the second while the phone is locked. Both are delivered, the short sound is heard, the lock and home screens show one new text until Messages opens, Messages takes both answers, and after a restart the phone still knows what it sent. The network is simulated, so nothing here shows that a real modem works |
| Apps that attack | `./sim.sh app`, and as part of `./sim.sh test` | Six hostile programs in place of the apps: one asks the shell and the keeper for everything that only the home screen, the keeper or Messages may ask, for the internet and for the passes of others, and five reach for pictures, the screen and packages that aren't theirs. All are stopped and the home screen goes on |
| Apps that send random messages | `./sim.sh app`, and as part of `./sim.sh test` | Six hostile programs in place of the apps. Each starts when it is touched and goes on in the background: it sends random messages to the shell, the keeper, the encryption and every service it gets a right to, such as the store, with the right words that it learned mixed in, and fills the memory it shares with them with random bytes. At least one may use the internet. No other part of the phone stops, the running apps can still be opened one after the other, all of them are frozen 12 seconds after the person left the last one, and the phone locks and opens with its passcode at the end. The choices differ each time. It doesn't look for leaked data, and no server answers, so what a hostile server sends isn't tried here |
| Services that were taken over | `./sim.sh app`, and as part of `./sim.sh test` | The five services that read what strangers send, for the modem, texts, the network, its encryption and web pages, are replaced by a hostile program. It sends random messages with every right that the service has, fills the shared memory with random bytes, answers wrongly or not at all, and stops and starts again. Nothing else stops, an open app keeps counting, and the phone locks and opens with its passcode. What such a service can do within its rights isn't prevented: here it claims billions of new texts. |
| Drivers that were taken over | `./sim.sh app`, and as part of `./sim.sh test` | The drivers of the network card and the speaker are replaced by a program that first never answers, and later answers at random, starts its device at random, and sends random lengths of packets and random samples. Nothing but the services for the network stops, and the phone sends, receives and shows texts. Random commands to the speaker and random places in the queues of both devices aren't tested, because they crash the emulator. A modem that never answers isn't tested either |
| Drivers the phone needs | `cargo test --release -p choscormobile-shell --test care --target <your computer>`, `./sim.sh app`, and as part of `./sim.sh test` | The drivers of the display, touch screen, power button and disk never answer for the first 10 seconds and then answer and notify at random until 30 seconds after the start, and the first two also write at random into the memory they may write. Nothing else stops, and once the real drivers are back, the phone takes a new passcode, opens an app, goes dark and opens again. A hostile disk driver in this test doesn't give the device wrong commands, and what the phone shows during the attack isn't checked |
| Fresh web page drawers | `cargo test --release -p choscormobile-shell --test allowance --target <your computer>` | The rule that lets apps have the process that draws web pages started afresh 8 times in a row and then once every 2 seconds. Starting it is expensive, and a hostile app that asked without end slowed the whole phone. All apps share this, so one app can use it up |
| Turns of notices and callers | `cargo test --release -p choscormobile-kcore --test taking_turns --target <your computer>` and `./prove.sh` | Proved for the code that chooses: after a notice was heard, a waiting caller comes before the next notice, a notice that gave way isn't lost, and it gives way only once. That the kernel asks this code at each receive is only tested |
| Apps in the background | `cargo test --release -p choscormobile-shell --test background --target <your computer>`, `./sim.sh boot`, and the phone test of the row above | In every state of a shell with three places for apps: exactly the apps behind others are frozen once 10 seconds pass without news for them, the one in front never is, and a frozen app wakes nobody. On the real kernel, a busy process stops counting while it is frozen and goes on from the same number. How much battery this saves isn't measured |
| Idle phone | `./sim.sh app`, and as part of `./sim.sh test` | The whole phone in the emulator with the home screen open and nobody touching it, 10 seconds after it opened, when it has joined the network: programs enter the kernel at most 3 times in 15 seconds that don't include a change of the clock. It doesn't measure battery use, and it doesn't see a wake-up that the kernel handles alone |
| Dark screen | `./sim.sh app`, and as part of `./sim.sh test` | The whole phone in the emulator: the button and 30 seconds without a touch both turn the screen black and lock the phone with an app open or the home screen open, a touch in the dark does nothing, 20 pictures taken while it lights up show only the lock or black, the passcode leads back to the app that was open, and programs enter the kernel at most 3 times in 15 dark seconds. A test of every state checks that no finger stays down. The top of the screen with the clock is compared only on this computer |
| Much memory | `./sim.sh app`, and as part of `./sim.sh test` | Four programs in place of the apps, each taking 50 MiB and reading all of it back. The one in front always gets its memory, because the shell closes the app in the background that was used longest ago, and nothing else stops |
| Reusing memory | `cargo test --release -p choscormobile-heap --target <your computer>` | 200,000 random steps from each of three starts: memory in use is never given out again, freed pieces join into one, and a full list of free pieces forgets memory instead of giving it out twice. Memory that was given back to the kernel is mapped again before it is used. The code that hands out the memory itself, in `user/src/heap.rs`, is only tested by the programs that run |
| Storage tests | `cargo test --release -p choscormobile-store --target <your computer>` | The store that runs on the phone, on a simulated disk: a power cut at every write of eleven different steps, and for large files at the first, last and some middle writes, with the unfinished writes kept, lost or torn. Also thousands of cuts, restarts and disk errors in a row, changed, moved and outdated blocks, a full disk, wear, random requests, and a power cut at every write of counting a wrong or right passcode, and of leaving or clearing messages on a locked phone |
| Storage on the phone | `./sim.sh storage`, and as part of `./sim.sh test` | The store, disk driver and kernel in the emulator: files survive a restart, apps can't reach each other's files, a stopped driver loses nothing, and killing the emulator while it saves loses no finished save. Killing it doesn't lose what the computer still holds in memory, so only the tests above cover that |
| Network card | `cargo test --release -p choscormobile-netcard --target <your computer>`, `./prove.sh` (Kani) and `./sim.sh boot` | Proved for everything a card can say and every state of its queues: the driver never gives the card a buffer twice, never calls one free that the card still has, never takes back one that the card doesn't have, and passes on only lengths that fit. On the real kernel, the emulator's router answers 40 questions in a row, packets that are too short, too long or from no buffer are refused, and the driver works again after a restart. `./sim.sh internet` also lets many packets wait for a slow card, and the other side checks that each arrives whole. No check covers that the contents of a packet are harmless |
| Internet packets | `cargo test --release -p choscormobile-internet --target <your computer>` and `./prove.sh` (Kani) | Reading and writing Ethernet, ARP, IPv4, IPv6, neighbor discovery, UDP, TCP, DHCP and DNS. What the phone writes is byte for byte what [Scapy](https://scapy.net/), another program, writes, and it reads what Scapy wrote. Packets cut at every length, packets with any one bit changed, and 900,000 random or damaged ones are refused or read without a crash. Proved with Kani: no frame of up to 46 bytes, no option list of up to 10 bytes in TCP or DHCP and 24 in neighbor discovery, and no name of up to 6 bytes can crash the reader or keep it busy forever, and neighbor messages from beyond a router never count. Checksums, answers from name servers and whole DHCP messages are only tested. Nothing on the phone uses this yet |
| Internet connections | The same commands | TCP as a client, against a small server written for the test. Everything arrives in both directions in all 32,768 ways in which the first 7 packets can arrive, get lost, arrive twice or arrive late, with either side finishing first, except when all 5 tries to connect are lost. Also 60 longer transfers with up to 30% of the packets disturbed, servers that vanish, have no room or never finish, and 240,000 nearly right packets from a stranger. A stranger who doesn't know the exact number can't reset a connection. An idle connection never wakes the phone. Proved with Kani: pieces that arrive out of order are never mixed up or counted as received when they were not, for up to 4 waiting pieces. Nothing else about connections is proved, and no other program's TCP has been tried yet |
| The phone in a network | The same commands | Getting an address over DHCP or from an IPv6 router, renewing it, finding names, and connecting, against a simulated router. Silent networks end every question and hardly wake the phone: fewer than 30 packets in the first hour. An idle phone sleeps until half of its lease is over. An app can't use or guess the connections of another, can't reach the phone itself, and reaches nearby devices only when its caller allows that. False answers about names, addresses and stations are ignored, closed ports stay silent, and 40,000 rounds with damaged packets never stop the phone. None of this is proved. The phone doesn't check that nobody else uses the IPv4 address it was given, and names are asked for without encryption, so the network can read and change them |
| Network service | `cargo test --release -p choscormobile-internet --target <your computer>`, `./sim.sh internet`, and as part of `./sim.sh test` | The process that reads everything from the network, in the emulator. With the emulator's own network, which is another program: it gets an address over DHCP, 1 MiB comes back unchanged over TCP, 6 lines at once keep their bytes apart, a line survives a restart of the driver, and the process starts afresh after its own restart. With a simulated network that sends 30 false packets with every answer: it finds a server by its name, gets 300 right answers, and then sends nothing for 9 seconds. Damage that the 16-bit checksum of TCP can't see is left out, because only encryption can notice it. None of this is proved. On the phone it only gets an address, because no app can use it yet |
| Web pages in the Browser | `cargo test --release -p choscormobile-page -p choscormobile-webdesk --target <your computer>`, `cargo test --release -p choscormobile-apphost --test browser --target <your computer>` and `./sim.sh app`, with OpenSSL | Reading, layout and drawing of pages, 3,000 random requests to the process that draws them, and two apps that never get each other's page. On this computer, with simulated servers: styles, links, forms, cookies, storage, what a script may load from another site, going back to the same place, and a page that comes back after the process that draws it stopped, a fresh process for each site, which cookies links and forms send to another site, and that nothing is asked of a known tracker. On the whole phone in the emulator: an address typed on the screen opens a page from OpenSSL with its styles, a link and the way back work, and a page that needs more memory than the process may have stops only that process, after which the next page opens. None of this is proved. Not tested: real sites on the whole phone. Not prevented: a page that takes over the process that draws it can act on its own site as the person, and can have the app go to another site, as any link can |
| The JavaScript engine for web pages | `cargo test -p choscormobile-script --target <your computer>`, and by hand `cargo run -p choscormobile-script --example suite --target <your computer> --config 'profile.dev.panic="unwind"' -- <a copy of github.com/tc39/test262> failed.txt language built-ins annexB intl402` | Language, library, patterns, modules, promises, and how numbers, dates, lists and words are written and ordered in 11 languages. That endless loops, endless memory and very deep nesting stop a script and never crash the engine, and 12,000 random or damaged programs. At commit `3bdf15a` of the official suite, 41,686 tests pass, 1,556 fail and 9,263 are left out, because they need a feature in `LEFT_OUT` of `script/examples/suite.rs`. None of this is proved. The official suite doesn't run on GitHub |
| What scripts can do with web pages | `cargo test --release -p choscormobile-page --test tab --target <your computer>`, and by hand `cargo run --release -p choscormobile-page --example wpt --target <your computer> -- <a copy of github.com/web-platform-tests/wpt> <one of its tests>` | Taps, touches, typing, timers, the order of scripts, history, and that pages which never end, grow without end or nest very deeply are stopped or drawn. That a canvas with a picture from another site can't be read, which the app decides, not the process that draws. At commit `d32c5c8f` of the web platform tests, 60,515 of 75,722 pass in `dom`, `html/dom`, `html/semantics/scripting-1`, `html/webappapis`, `uievents`, `css/selectors`, `css/cssom` and `css/cssom-view`, 8,987 of 10,690 in `url`, and 1,861 of 3,348 in `html/canvas/element`. Most of the others need frames, custom elements, video or colors outside sRGB. `LIST=1` with folders lists their tests. These tests don't run on GitHub |
| Encryption | `cargo test --release -p choscormobile-tls --target <your computer>`, with OpenSSL 3 | TLS 1.3 with [rustls](https://github.com/rustls/rustls) and [RustCrypto](https://github.com/RustCrypto), against OpenSSL's server: every kind of certificate, cipher and key exchange that the phone offers, and 300 KB unchanged. The exchange that is also meant to hold against quantum computers is checked against a recorded connection to a server in Go. Refused: a wrong name, a certificate that is out of date, signed by itself or by someone unknown, a server with only TLS 1.2, false signatures of every kind, unsafe keys, changed bytes, and a line that is cut off before its end. 3,000 rounds of noise never crash it. None of this is proved: it rests on those outside libraries, and not all of them had an outside review. The phone doesn't notice yet when a certificate is withdrawn early. No app can use this yet |
| The real internet on this computer | `cargo test --release -p choscormobile-apphost --test network --target <your computer>`, with OpenSSL 3 | What `./app.sh --online` uses, against OpenSSL's server on this computer: a page arrives directly and through a proxy, and an unknown authority, a missing server and a proxy that refuses give the right failure. No test reaches the real internet |
| Web requests | `cargo test --release -p choscormobile-web --target <your computer>` | HTTP/1.1 as a client. Every way to end an answer is read in pieces of every size, and an answer that is cut off never looks whole. Refused: an address without encryption, a move to one, an answer that two programs could read in two ways, and more than a fixed size of everything. Nothing that an app writes into a field can start another field. A move to another server takes no passwords or cookies along, and endless moves end. 200,000 damaged answers never crash it, and give the same result whole and in pieces. None of this is proved. No app can use it yet |
| Encryption between apps and the network | The same command, `./sim.sh internet`, and as part of `./sim.sh test`, with OpenSSL | The process that all connections of apps go through. In the emulator, against OpenSSL's server: an app without permission can't connect and can't give itself the permission, another app can't see, read or close a line, a server with a wrong or unknown certificate is refused, 1 MiB arrives unchanged, taking the permission away closes the lines at once, nothing that an app read is left in the shared memory when its place gets another app, and after a restart nobody has the permission. Without the emulator: the network service sees no readable byte, a server that never greets is given up after 30 seconds, and a flood takes a fixed amount of work at once. The process in this test also trusts a test authority, which the one for the phone doesn't know. None of this is proved. The process also runs on the phone, where the next row checks it |
| Apps on the internet | `cargo test --release -p choscormobile-catalog --test access --test connections --target <your computer>`, `cargo test --release -p choscormobile-apphost --test phone --target <your computer>`, `./sim.sh app`, and as part of `./sim.sh test`, with OpenSSL | The rules of the permission: no pass before the person allows it, and none left after the app closes, the phone locks, the person takes it back or the app is removed. On this computer, with simulated servers: the question, both answers, taking the permission back in Settings, each reason for a failure, and that an app can't answer for the person. On the whole phone in the emulator: an app reads 1 MiB from OpenSSL after the person allows it, again after the phone was locked, and after a restart without a second question, gets nothing from servers that the phone doesn't trust, and nothing at all when refused. None of this is proved. Not tested in the emulator: taking the permission back in Settings, names of servers, and a crash of the network service or the encryption while an app uses it |
| Text messages | `cargo test --release -p choscormobile-sms --target <your computer>` | Reading and writing SMS: every letter of the basic alphabet, every Vietnamese letter, where a long text is cut, Vietnamese numbers in every usual form, company names, delivery reports, and 800,000 random or damaged messages. `every_delivery.rs` runs the SMS service through every order of events for one text in and one text out, of two parts each, with a full disk, a phone that locks and unlocks, and up to two power cuts, modem restarts or app crashes: no text is lost, and neither the network nor the app gets anything twice. With locking, it tries at most one busy network answer, and eight without. The service remembers the last 16 parts the app took, so an older one that the network repeats would show again. |
| Simulated mobile network | `cargo test --release -p choscormobile-modem --target <your computer>` | The same service against a small mobile network that answers, refuses, is busy, and repeats what the phone didn't confirm. Also a flood of texts, a modem that never runs out of events, a missing part, and two long texts with the same number |
| Every valid state | `cargo test --release -p choscormobile-kcore --target <your computer>` | Rights and messages: every step from every valid state of a system with 3 processes, 2 endpoints and 2 rights per process. Each step keeps the system valid, delivers only to the process that the right names, and gives a process a new right only if the sender held it, the process created it for its own endpoint, or a supervisor restarted it. Message contents are fixed, and a waiting message carries one of 3 rights |
| Proofs of the design | `./prove.sh` ([Verus](https://github.com/verus-lang/verus)) | Rights and messages, for any number of processes, endpoints and rights: each step keeps the system valid, calls, replies and received messages give away only the right that was attached, and nobody keeps waiting for a stopped process |
| Proofs of the messaging code | `./prove.sh` (Verus) | The code in `kcore/src/system.rs` and `queue.rs` does what that design says in every case, for up to 256 processes, endpoints and rights per process. It can't crash, read outside an array or loop forever. The functions in `guarded.rs`, the only way for the rest of the kernel to change this state, keep it valid in whatever order they are called: a step for a process that isn't running, a restart of one that hasn't stopped and a right to something unknown change nothing. That no other code reaches the state rests on Rust's private fields. Messages arrive unchanged with the sender's badge, and a call, reply or receive changes no process that isn't part of it. The process that runs next is ready, isn't on another core, and nobody else who is ready and waiting is more urgent |
| Guessing processors | `cargo test --release -p choscormobile-kcore --test guessing --target <your computer>`, `./prove.sh` (Kani), and `./sim.sh boot` | Proved for every possible identity of a processor: the kernel goes without protection only on a Cortex-A53 or A55, or when the processor hides the kernel's memory and forgets the history itself. In the emulator, the kernel replaces the history on a Cortex-A76, doesn't on an A53, and refuses an A57. With its own page tables the kernel passes the same checks: at boot it looks up each page of its image through the tables that a process gets, and it stops when a process that reads a kernel address finds a page there. QEMU doesn't guess like a real processor, so nothing here shows that an attack fails. Clearing the history with one instruction was never run |
| Parts of other phones | `./sim.sh boot`, `cargo test --release -p choscormobile-kcore --test random --test interrupts --target <your computer>`, and `cargo test --release -p choscormobile-startup --test place --target <your computer>` | All checks of the boot test also pass with version 3 of the interrupt controller, when the firmware starts the kernel at a higher privilege level, and when the first piece of memory is too small, so that the system moves to the next one. The choice of a place is tried with every pair of taken parts in a small memory. Reading the cores from a description, and damaged descriptions, are tested on your computer. One boot and one random attack use a description that calls two of four cores slow, but the emulator runs them all equally fast. Only tested on your computer: cores with the addresses that mixed slow and fast processors use. Not tested: leaving off a core that can't be protected, because the emulator has no mixed processors |
| Several cores | `cargo test --release -p choscormobile-kcore --test cores --test stopping_across_cores --target <your computer>`, `./prove.sh` (Verus), and every test in the emulator, on 2 cores unless `CORES` says otherwise | Proved for the code in `kcore/src/cores.rs` that keeps track of who runs where, for any number of cores and up to 256 processes: no process is ever on two cores, one that is frozen or already on a core can't be put on another, and taking a process off its core changes no other core. That the kernel stops a process on its core before it gives its memory away is only tested. Tested: every state of 3 cores and 4 processes: no process is on two cores, a frozen one gets none, a waiting one gets the least urgent core, and one that moves goes only to an idle core that suits it and stays there. In a model of the lock with two cores, each order of steps in which they stop each other's processes ends, and no core still uses the memory that is given back. The model is written by hand, so it doesn't prove that `kernel/src/lock.rs` does the same. The measurements use one core |
| Proofs of waiting and supervision | `./prove.sh` (Verus) | The code in `kcore/src/waits.rs`, for up to 256 processes: a notice wakes a process that waits for it, or is kept until it is taken, and wakes nobody else. A process past its deadline is found, the earliest deadline is the one reported, and ending a wait leaves nothing of it behind. In `system.rs`: only the holder of the right to supervise a process can name it to stop or restart it. That the kernel calls this code at the right moment is only tested |
| Proofs of the lock | `./prove.sh` (Verus) | The design in `proofs/turns.rs`, for any number of cores up to 2^32 and any number of rounds: two cores are never in the kernel at once, they get in in the order they came, one of those in line can always go on, and the numbers can start again from 0. It treats each look at memory as one step that sees the latest value |
| The lock in every order | `cargo test --release -p choscormobile-lock --target <your computer>` | The code in `lock/src/lib.rs`, in every order of its steps, where a core may see old values as long as the memory rules of Rust allow it. With 3 cores, one going in twice, and with 2 cores going in three times: one core at a time uses the kernel, and it sees what the last one did. A process loses its memory only after its core has left the process's tables. It is a small search of our own, and it doesn't cover memory reads that a processor moves after later writes |
| Proofs of memory ownership | `./prove.sh` (Verus) | The code in `kcore/src/frames.rs`, for up to 65,535 pages and 256 processes: a page that is handed out was free, it has one owner at a time, no process gets more than its quota, a process below its guaranteed amount always gets a page whatever the others hold, no page is ever lost, stopping a process frees all its pages and nobody else's, and a page that is given back is freed only if the one who gives it owns it, and no other page changes. It can't crash or loop forever. A page is cleared each time it is handed out, and the kernel has no other way to ask for a page. The proof assumes that the kernel's `clear_page` really writes zeros to the page it is given, which is only tested. It doesn't cover what processes write into memory that they share, such as the pictures of apps and the buffers of drivers |
| Proofs of the walls between apps | `./prove.sh` (Verus), and `cargo test --release -p choscormobile-kcore --test spaces --target <your computer>` | The code in `kcore/src/spaces.rs`, the only way for the kernel to change the page tables of a process, for up to 65,535 pages, any number of tables and every address: what a process reaches is either a page that it owns and nobody else reaches, or one outside the pool of pages that the kernel shared with that process. No process reaches a page table. Each step changes exactly the one page it is about, and nothing for any other process. No page of a process is both writable and executable, or runs as the kernel. A new page is empty unless the kernel filled it, and stopping a process leaves it nothing. Whatever processes write into the pages that they reach, and whatever is in free pages, gives nobody anything more. The proof assumes that the processor reads the tables as the code does, that `kernel/src/memory.rs` reads, writes, fills and clears the page it is asked to, that nothing else in the kernel and no device writes into a page table, and that the processor forgets an address before its page is used again. Those are only tested, and so is which pages `kernel/src/manifest` shares with whom. In the test, three processes fill their pages with false table entries during 60,000 random steps, and a separate reader of the tables finds exactly what each was given |
| Proofs of the code | `./prove.sh` ([Kani](https://github.com/model-checking/kani)) | For every possible input: in the kernel's own tables, a new mapping makes exactly one page or one block of 2 MiB reachable, and adding a page to tables that already hold others changes no other page, as long as each table is used in only one place (for tables at 8 possible addresses), nothing can be mapped over such a block, no page is both writable and executable, no process page runs as the kernel and no kernel page is open to processes. In a pool of 4 frames and 2 owners: an allocated frame was free, and releasing touches only its owner's frames. Any four raw touch events from a fresh start give only known fingers on the screen, and never crash the reader. Every request that the disk driver accepts stays on the disk. A process that used up its time isn't urgent again before the next period, for 3 processes and any times. With 3 cores, one that is started always wakes up by the earliest deadline, waiting work goes to a started core that does something less urgent, if there is one, and a process that was handed to another core isn't handed on. No sound ever crashes the speaker or gets louder than its limit, and a device that lies about its buffers is noticed. Any record that says where the store begins is refused or has safe settings, a file's size always fits its blocks, and on a disk of 8 blocks a new block was free. Reading the address of a text message, the header in its first 12 octets, its date, and a body of up to 12 octets never crashes, and a part never claims a place that its message doesn't have |

`rustc -vV` prints the name of your computer's target on its `host` line.

What this leaves open:

- The kernel can change messages and rights only through `kcore/src/guarded.rs`, which is proved to
  refuse a step at the wrong moment. Nothing proves that `kernel/src/kernel.rs` picks the right
  step for each kernel call, and names the process that made it. That is only tested.
- Those proofs describe one step at a time. That only one core is in the kernel is proved for the
  design of the lock. That its code in `lock/src/lib.rs` works, and that a core sees what the last
  one wrote, is tested in every order, but only for 3 cores and a few rounds. The emulator on an
  Intel or AMD computer hides some mistakes in the order of memory writes.
- That proof doesn't cover which status a caller reads, or the number of the slot where a
  received right was put. Every valid state and the boot test check those.
- Starting the other cores is only tested: that each gets a stack of its own, turns on its memory
  protection and then waits for the lock. That happens in assembly and in settings of the processor.
- The assembly and unsafe code in `kernel`, `loader` and `settings` is only tested. QEMU clears stale address
  translations by itself, so `./sim.sh test` checks that the kernel ran the instruction that
  clears them, not its effect.
- The encryption comes from the [RustCrypto](https://github.com/RustCrypto) crates. Nothing here
  proves it. NCC Group reviewed an early version of the ChaCha20-Poly1305 crate in 2020, and we
  know of no such review of the Argon2 crate.
- That a power cut never mixes two saves is tested, not proved.
- Someone who copies the phone's storage can try passcodes on another computer, where the waiting
  times don't apply. Only the slow Argon2 step holds them back, so a passcode of 6 digits is weak
  against that. A real phone needs a secret inside its chip.
- Locking the phone closes the storage, but apps that are running stay in memory.
- An app in front can make the shell close the apps in the background, one by one, by asking for
  memory. They keep what they saved.
- Everything assumes that the compiler, the processor and the proof tools are correct.

## Layout

| Path | Purpose |
|---|---|
| `app.sh` | Builds and runs an app on this computer |
| `apps/` | Example apps |
| `system/apps/` | The apps on every phone: Calculator, Clock, Notes, Contacts, Calendar, Messages, Photos, Files, Settings and Browser. They are ordinary apps without extra rights. `shared/` holds the look and the helpers that they have in common |
| `sdk/` | What apps are written with: `ui.luau` is the public part |
| `ui/` | Layout, text and drawing, without unsafe code or outside crates |
| `luau/` | The safe Rust side of the Luau engine, with its memory and time limits |
| `third_party/luau/` | The Luau engine itself, in C++. The only other C++ is two small files around it, in `luau/src/`, and the C++ headers that its compiler needs, in `clib/include/` |
| `signature/` | Signs and checks app packages and the system. Uses nothing from outside |
| `package/` | How an app is packed. Holds no engine, so any program can read what an app says about itself |
| `catalog/` | The list of apps: their names, numbers and the rules for installing one |
| `keeper/` | The process that opens the storage, installs and removes apps, and gives each app the right to its own files |
| `app/` | One running app: its engine, its screen, what it saved and what it asks for. Works without a system library |
| `shell/` | Decides which app is on screen and who gets each touch, without unsafe code or dependencies |
| `system/` | The home screen, with the bar and the list of running apps |
| `clib/` | The few C library functions that the engine needs on the phone, written in Rust |
| `appbox/` | The process that runs one app on the phone: its memory, its screen and its touches |
| `apphost/` | Runs an app, or the whole phone, in a browser page on a computer |
| `sim.sh` | Installs, builds, boots, tests and measures |
| `.claude/skills/` | How Claude proves, tests and measures each part, and reports what is not proved |
| `prove.sh`, `proofs/` | Runs every proof, and the proved description of the messaging rules |
| `check.sh`, `deny.toml`, `tools/check` | The code checks and their rules |
| `loader/` | Starts first, and starts the system only when its signature is right. `boot.s` is its handwritten assembly |
| `startup/` | The form of a signed system, the check of its signature, and the steps that install one, without unsafe code |
| `slots/` | Which of the two copies of the system starts, their marks, the counter for the age, and where each lies in flash memory. `flash.rs` writes to the chip |
| `updater/` | Two processes: one says that the running copy of the system works, and `installer.rs` writes an update over the other copy |
| `signer/` | Signs the system on the computer that built it |
| `settings/` | Reads the files that the emulator hands over to the kernel |
| `notice/` | Draws the reason on the screen when the kernel has to stop |
| `kcore/` | The kernel's decisions, without unsafe code or hardware access: rights, messages, memory ownership, page tables |
| `kernel/src/kernel.rs` | Carries out kernel calls and switches between processes |
| `kernel/src/manifest.rs`, `manifest/` | The fixed lists of processes, and what each may do: `rules.rs` with the rules that every list must follow, `checks.rs` with the referee and the attackers, `storage.rs` with the store, `internet.rs` with the network service, `encryption.rs` with the encryption in front of it, `netbox.rs` and `tlsbox.rs` with what the lists share about those two processes, and `app.rs` with the store, its keeper, the network service and its encryption, the shell, the home screen and 6 places for apps |
| `kernel/src/memory.rs`, `processor.rs` | Access to physical memory and processor registers |
| `kernel/src/board.rs` | Everything specific to the simulated board |
| `kernel/src/interrupts.rs` | The interrupt controller, versions 2 and 3 |
| `kernel/src/phone.rs` | What the firmware says about the phone |
| `kernel/src/boot.s`, `exceptions.s`, `copy.s` | The handwritten assembly files of the kernel: startup, entering and leaving the kernel, and copying memory. Jumping out of an error in the app engine takes a few more lines, in `clib/src/jump.rs` |
| `kernel/build.rs`, `link.ld` | Builds the processes into the image, and where it sits in memory |
| `lock/` | Lets one core at a time into the kernel, in the order they came |
| `heap/` | Decides which free memory a program uses next, and joins freed pieces |
| `internet/` | The packets of a network, without unsafe code: each is read with a fixed limit, or refused. Also connections over TCP, the phone's addresses and its questions about names, each with a fixed amount of memory |
| `tls/` | Encrypted connections: TLS 1.3 from outside libraries behind a small layer of our own, with a limit on memory and a fixed list of authorities. Also the lines of each app, kept apart, and the permission to have them |
| `tlsbox/` | The encryption's process, between apps and the network service: apps see only readable bytes, the network service only encrypted ones. It controls no device or process. Also the client's side, and the checks that `./sim.sh internet` runs |
| `web/` | Web requests for apps: writes the question, reads the answer with a limit on every size, and follows moves. It knows nothing of the network, and runs inside the app's own process, without unsafe code |
| `page/` | Web pages: reads HTML, CSS, SVG and fonts, lays them out and draws them, follows touches, links, forms and frames, and gives scripts the page to change. Without unsafe code or outside crates |
| `script/` | JavaScript for web pages: reads it, turns it into small steps and runs them, with a limit on steps, memory and depth. It writes numbers and dates in 11 languages, and in others like in English. It makes no machine code, and gives a page no clock, no files and no network by itself. Without unsafe code or outside crates |
| `unpack/` | Unpacks gzip, zlib and Brotli with a limit on the size |
| `webdesk/` | The orders that an app gives about its web page, and how they and the picture cross to the process that draws it. Without unsafe code |
| `webbox/` | The process that reads and draws web pages for apps. It reads bytes from strangers, and controls no device or process |
| `netbox/` | The network service's process: the only one that reads packets from strangers. It can send packets and tell its one client about news, and controls no device or process. Also the client's side, and the checks that `./sim.sh internet` runs |
| `netcard/` | Follows which buffers the network card has, checks lengths, and lays out the memory it shares with the driver |
| `disk/` | Checks requests to the disk, and lays out the memory it shares with the driver |
| `modem/` | The simulated mobile network. A driver for a real modem has to offer the same `Line` from `sms/src/line.rs` |
| `sms/` | Text messages, without unsafe code: their format, where bytes from strangers are read, and the service that sends, keeps and joins them |
| `sound/` | The notes of each sound, the orders to the sound device, and the memory it shares with its driver |
| `store/` | Encrypted files that survive power cuts, without unsafe code |
| `store-api/` | The requests and answers between the store and its clients |
| `textbox/` | Two processes: the SMS service, which reads bytes from strangers and is the only one that talks to the modem, and the simulated modem |
| `storebox/` | The store's process: its memory, and how it reaches the disk driver and its clients |
| `touch/` | Turns the touch screen's raw events into fingers |
| `user/` | The processes: console, disk, display, touch, button, speaker, echo, attacker and the referee that checks the result |
