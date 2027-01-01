# ChoscorMobile

An operating system for mobile phones, written from scratch in Rust. It is at an early
stage: today a small kernel boots on a simulated ARM64 machine and runs 18 isolated
processes. They exchange messages, 15 of them attack the system, and the kernel contains
each attack. Then it turns itself off.

## Run it

```sh
./sim.sh
```

The first run offers to install what is missing: [QEMU](https://www.qemu.org/) (the
emulator), a C compiler (Rust's build scripts link with it) and [rustup](https://rustup.rs/)
(which installs the Rust version pinned in `rust-toolchain.toml`, and adds itself to your
shell's `PATH`). You should see
(shortened here):

```
ChoscorMobile kernel
  privilege level : EL1, started at EL1
METRIC boot_ns 2689440
METRIC loaded_bytes 94208
METRIC memory_bytes 311296
  ok     two processes exchange a message
  ok     calling without a capability is denied
  ...
  [kernel] stopped attacker 2: data access at 0xffffff8040200000
  ok     attack contained: ReadKernelCode
  ...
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

`apps/shapes.luau` shows drawing: shapes, your own paths, gradients, shadows, `:clip`,
`:rotation`, grids, and parts of a screen with their own theme or tint.

An app can also be a folder: `main.luau`, more files that it loads with
`require("./name")`, and `.png` pictures that it shows with `ui.Picture("name")`.

`ui.Text` takes words or a list that mixes words with other texts, each with its own weight,
color, underline or `:onTap`. `:lineSpacing`, `:letterSpacing`, `:truncate`, `:shrinkText`,
`:textCase` and `:evenDigits` change every text inside a view.

Sizes come from the views themselves. `:aspectRatio`, `:fixedSize` and `:layoutPriority` change
how a view shares space, `ui.Measured` builds a view from the space it gets, and `:onResize`
reports where a view ended up. `ui.scroller()` scrolls to a row or a place, `:onScroll` reports
the place, and `ui.env` holds the theme, screen size and text size. A screen that reads a value
from `ui.env` changes with it. `ui.effect` runs an action again whenever a state it read changes.

`ui.saved("name", value)` is a state that comes back when the app opens again. Run an app with
`--keep FILE` to keep those values between runs. An app can save up to 1 MiB. `ui.now`,
`ui.add` and `ui.formatDate` work with dates, `:focused` opens the keyboard from a state, and
`apps/planner.luau` shows them with menus, choices and the date picker.

Built-in controls describe themselves to a screen reader, and `:describe` changes the words.
Add `--speak` to print what a screen reader would read. `ui.copy`, `ui.openLink`, `ui.share`,
`ui.announce` and `ui.buzz` ask the phone for something. The simulator only prints these.

`ui.Pages` turns pages sideways, `:snaps` makes any scroll view stop at pages or views, and
`:pinned` keeps a header at the top of one. A sheet follows the finger, closes when it is
pulled down, and can rest at several `sizes`. `:keyboard`, `:submitLabel` and `:capitals` fit
the keyboard to a text field.

Lists take `:selection` for one or many chosen rows, and rows take `:badge` and `:row`.
`:scroll({ start = "bottom" })` suits a chat, `:bar` keeps a view at the top or bottom,
`:popover` opens a small panel beside a view, `:redacted` hides words that are not ready, and
`ui.FitFirst` shows the first view that fits.

Hold a word in a text field to cut, copy or paste it. `:selectable` allows copying from other
text. Lists take `:onMove` to reorder rows after a long press. `ui.Flow` wraps views like words,
`ui.Arrange` places them where a function says, and `:report` passes values to the views outside.

`:blur`, `:saturation`, `:mask` and `:blend` change how a view is drawn, and
`:background({ material = "thin" })` shows what is behind it, out of focus.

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

- **It shows** that processes run isolated from each other and from the kernel on an
  emulated ARM64 processor.
  Later it can also stand in for a display, touch input, storage and a network.
- **It doesn't show** that the system runs on a real phone. It has no cellular modem
  (so no SMS), Wi-Fi or Bluetooth chip, no phone bootloader, and none of a phone's own
  drivers. Its speed and battery use say nothing about real hardware.

The first 64 MiB of simulated memory start filled with junk instead of zeros, because a real
phone's memory isn't cleared either. Code that forgets to clear its memory fails here too.

## The kernel

The kernel is a microkernel. It does only what must be privileged: memory, processes,
messages between them, and time. Drivers and services are ordinary processes; even the
serial console is one.

- A process can use only what it was given. Each right is a capability in the process's
  own table, and processes name rights by position in that table.
- Each process has its own address space and a fixed memory quota. Memory is cleared
  before it is handed out. No memory is ever both writable and executable.
- Messages are four 64-bit words. A caller waits for its reply, and the kernel switches
  straight to the receiver.
- A message can carry a right. The receiver gets a copy in a free slot, and the sender must
  hold the right itself. A service can create new rights to call it, each with its own
  badge, so it knows which client is calling.
- A supervisor can wait until a process stops and restart it from its original image, with
  its original rights and empty memory. Callers of a stopped process get an error instead of
  waiting forever.
- Every 10 ms another process gets a turn, so one that never stops can't freeze the rest.
- A process can wait for a message until a deadline. When nobody has work, the processor
  sleeps until the next deadline, without a periodic tick.
- Processes can use floating point. Their registers are saved and cleared like all others.

Not built yet: taking back a right that was passed on, shared memory, priorities, several processor cores, and protection against speculative execution
attacks such as Spectre.

## Tested and proved

| Layer | Command | What it covers |
|---|---|---|
| Boot test | `./sim.sh test` | The real kernel in the emulator: messages, refused requests, 15 attacks, quotas, passing rights, restarting a crashed process, and deadlines, and that no process sees another's registers or memory |
| Every valid state | `cargo test --release -p choscormobile-kcore --target <your computer>` | Rights and messages: every step from all 17,789,470 valid states of a system with 3 processes, 2 endpoints and 2 rights per process. Each step keeps the system valid, delivers only to the process that the right names, and gives a process a new right only if the sender held it, the process created it for its own endpoint, or a supervisor restarted it. Message contents are fixed, and a waiting message carries one of 3 rights |
| Proofs of the design | `./prove.sh` ([Verus](https://github.com/verus-lang/verus)) | Rights and messages, for any number of processes, endpoints and rights: each step keeps the system valid, calls, replies and received messages give away only the right that was attached, and nobody keeps waiting for a stopped process |
| Proofs of the code | `./prove.sh` ([Kani](https://github.com/model-checking/kani)) | For every possible input: a new mapping makes exactly one page reachable, no page is both writable and executable, no process page runs as the kernel and no kernel page is open to processes. In a pool of 4 frames and 2 owners: an allocated frame was free, and releasing touches only its owner's frames |

`rustc -vV` prints the name of your computer's target on its `host` line.

What this leaves open:

- The Verus proof is about `proofs/messaging.rs`, a description of the messaging rules, not
  about the code in `kcore/src/system.rs`. No tool checks that the two agree. The code itself
  is covered by the check of every valid state, at its small size.
- Kani can't check that code yet: versions 0.67 and 0.69 wrongly report that a value just
  written to an array of processes reads back differently.
- The assembly and unsafe code in `kernel` is only tested. QEMU clears stale address
  translations by itself, so `./sim.sh test` checks that the kernel ran the instruction that
  clears them, not its effect.
- Everything assumes that the compiler, the processor and the proof tools are correct.

## Layout

| Path | Purpose |
|---|---|
| `app.sh` | Builds and runs an app on this computer |
| `apps/` | Example apps |
| `sdk/` | What apps are written with: `ui.luau` is the public part |
| `ui/` | Layout, text and drawing, without unsafe code or outside crates |
| `luau/` | The safe Rust side of the Luau engine, with its memory and time limits |
| `third_party/luau/` | The Luau engine itself, the only C++ in the system apart from two small files in `luau/src/` |
| `app/` | One running app: its engine, its screen, what it saved and what it asks for. Works without a system library |
| `apphost/` | Runs an app in a browser page on a computer |
| `sim.sh` | Installs, builds, boots, tests and measures |
| `.claude/skills/` | How Claude proves, tests and measures each part, and reports what is not proved |
| `prove.sh`, `proofs/` | Runs every proof, and the proved description of the messaging rules |
| `check.sh`, `deny.toml`, `tools/check` | The code checks and their rules |
| `kcore/` | The kernel's decisions, without unsafe code or hardware access: rights, messages, memory ownership, page tables |
| `kernel/src/kernel.rs` | Carries out kernel calls and switches between processes |
| `kernel/src/manifest.rs` | The fixed list of processes, and what each may do |
| `kernel/src/memory.rs`, `processor.rs` | Access to physical memory and processor registers |
| `kernel/src/board.rs` | Everything specific to the simulated board |
| `kernel/src/boot.s`, `exceptions.s`, `copy.s` | All the handwritten assembly files: startup, entering and leaving the kernel, and copying memory |
| `kernel/build.rs`, `link.ld` | Builds the processes into the image, and where it sits in memory |
| `user/` | The processes: console, echo, attacker and the referee that checks the result |

## Licence

ChoscorMobile is open source under the [Apache License 2.0](LICENSE). The Luau engine and
the fonts keep their own licences, listed in [NOTICE](NOTICE).
