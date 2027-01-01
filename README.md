# ChoscorMobile

An operating system for mobile phones, written from scratch in Rust. It is at the
very beginning: today it boots on a simulated ARM64 machine, prints a message and
turns itself off. The kernel design is still being decided.

## Run it

```sh
./sim.sh
```

The first run offers to install what is missing: [QEMU](https://www.qemu.org/) (the
emulator), a C compiler (Rust's build scripts link with it) and [rustup](https://rustup.rs/)
(which installs the Rust version pinned in `rust-toolchain.toml`, and adds itself to your
shell's `PATH`). You should see:

```
ChoscorMobile: hello from Rust on bare-metal ARM64
  privilege level : EL1
  image in memory : 77 KiB
  memory check    : passed
METRIC boot_ns 963000
METRIC loaded_bytes 12304
METRIC memory_bytes 77856
BOOT OK
```

`./sim.sh test` does the same but fails unless the system reports a good boot, so it
can be used in automation. `./sim.sh --help` lists the rest.

| System | Status |
|---|---|
| Ubuntu 24.04 (x86-64, QEMU 8.2) | Tested on every pull request that can affect the boot, including a first install |
| Other Ubuntu or Debian, Fedora, Arch | Supported by the script, not tested yet |
| macOS 15 with Homebrew (Apple silicon) | Tested daily, and when `sim.sh` or the Rust setup changes |
| Windows | Only inside WSL2, not tested yet |

## Check it

```sh
./check.sh
```

This runs every code check in a few seconds: no comments, only the allowed documents, no
outside crates in the kernel, formatting, lints, shell scripts, known vulnerabilities,
licences, unused dependencies and workflow safety. `./check.sh planted` breaks each rule in
a copy and fails unless the checks notice.

## Run an app

Apps are written in [Luau](https://luau.org/), with views that redraw when the state they
read changes. This is all of `apps/counter.luau`:

```luau
--!strict
local ui = require("@choscormobile/ui")

return function()
	local count = ui.state(0)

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

`apps/` has more: `controls.luau` shows every control, `notes.luau` has a list and pages, and
`styles.luau` shows styling.

This runs the app on your computer and prints an address to open in a browser. The browser
only shows the picture and passes on touches: our own Rust code does the layout, the text
and the drawing. `./app.sh --help` lists the options. Apps don't run on the simulated
phone yet.

### Style an app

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
screens, tabs, search fields, swipe actions, sheets and alerts work the same way. To reuse a set of changes on any view, write a
function and pass it to `:apply`. To hand your own values down to the views inside, use
`ui.key`, `:provide` and `ui.use`.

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

Views take `:onTap` (also for two taps), `:onLongPress`, `:onDrag`, `:onPinch`, and
`:swipeActions` inside a list. In the browser, hold Alt while dragging to pinch with a
mirrored second finger. `apps/inbox.luau` shows them together.

Any action can pause with `ui.wait(seconds)` without stopping the screen. `:task` runs an
action for as long as its view is there, and `:refreshable` runs one when a list is pulled
down.

An app can use up to 64 MiB of memory and a limited number of steps for each touch. It is
stopped when it goes over either limit. Both limits are tested, not proved.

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
are no limits: `measure` fails only if the system doesn't boot or report. Battery use, heat and processor cycles can only
be measured on a real phone.

Boot instructions are counted with QEMU's `-icount shift=0`, which moves the emulated clock
forward 1 ns per instruction, so the kernel's nanoseconds are instructions in that run.

To add a timing, print this line from the kernel, in whole nanoseconds. `measure` picks it
up without changes, and also reports it in instructions:

```
METRIC message_round_trip_ns median=900 p99=1200 max=4000 samples=10000
```

## What the simulator shows, and what it doesn't

QEMU's `virt` board is a generic ARM64 computer, not a model of any phone.

- **It shows** that our code runs at kernel privilege on an emulated ARM64 processor.
  Later it can also stand in for a display, touch input, storage and a network.
- **It doesn't show** that the system runs on a real phone. It has no cellular modem
  (so no SMS), Wi-Fi or Bluetooth chip, no phone bootloader, and none of a phone's own
  drivers. Its speed and battery use say nothing about real hardware.

The first 64 MiB of simulated memory start filled with junk instead of zeros, because a real
phone's memory isn't cleared either. Code that forgets to clear its memory fails here too.

The boot test is a test, not a proof. Nothing is formally verified yet.

## Layout

| Path | Purpose |
|---|---|
| `app.sh` | Builds and runs an app on this computer |
| `apps/` | Example apps |
| `sdk/` | What apps are written with: `ui.luau` is the public part |
| `ui/` | Layout, text and drawing, without unsafe code or outside crates |
| `luau/` | The safe Rust side of the Luau engine, with its memory and time limits |
| `third_party/luau/` | The Luau engine itself, the only C++ in the system |
| `apphost/` | Runs an app in a browser page on a computer |
| `sim.sh` | Installs, builds, boots, tests and measures |
| `.claude/skills/` | How Claude proves, tests and measures each part, and reports what is not proved |
| `check.sh`, `deny.toml`, `tools/check` | The code checks and their rules |
| `kernel/src/boot.s` | All the handwritten startup assembly: note the time, set the stack, clear memory, enter Rust |
| `kernel/src/main.rs` | The boot message and memory check |
| `kernel/src/board.rs` | Everything specific to the simulated board: serial port and power-off |
| `kernel/link.ld` | Where the image sits in memory |
