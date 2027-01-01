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

The boot test is a test, not a proof. Nothing is formally verified yet.

## Layout

| Path | Purpose |
|---|---|
| `sim.sh` | Installs, builds, boots, tests and measures |
| `check.sh`, `deny.toml`, `tools/check` | The code checks and their rules |
| `kernel/src/boot.s` | All the handwritten startup assembly: note the time, set the stack, clear memory, enter Rust |
| `kernel/src/main.rs` | The boot message and memory check |
| `kernel/src/board.rs` | Everything specific to the simulated board: serial port and power-off |
| `kernel/link.ld` | Where the image sits in memory |
