# ChoscorMobile

An operating system for mobile phones, written from scratch in Rust. It is at the
very beginning: today it boots on a simulated ARM64 machine, prints a message and
turns itself off. The kernel design is still being decided.

## Run it

```sh
./sim.sh
```

The first run offers to install what is missing: [QEMU](https://www.qemu.org/) (the
emulator) and [rustup](https://rustup.rs/) (which installs the Rust version pinned in
`rust-toolchain.toml`, and adds itself to your shell's `PATH`). You should see:

```
ChoscorMobile: hello from Rust on bare-metal ARM64
  privilege level : EL1
  image in memory : 77 KiB
  memory check    : passed
BOOT OK
```

`./sim.sh test` does the same but fails unless the system reports a good boot, so it
can be used in automation. `./sim.sh --help` lists the rest.

| System | Status |
|---|---|
| Ubuntu 24.04 (x86-64, QEMU 8.2) | Tested, including a first install |
| Other Ubuntu or Debian, Fedora, Arch | Supported by the script, not tested yet |
| macOS with Homebrew | Supported by the script, not tested yet |
| Windows | Only inside WSL2, not tested yet |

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
| `sim.sh` | Installs, builds, boots and tests |
| `kernel/src/boot.s` | All the handwritten startup assembly: set the stack, clear memory, enter Rust |
| `kernel/src/main.rs` | The boot message and memory check |
| `kernel/src/board.rs` | Everything specific to the simulated board: serial port and power-off |
| `kernel/link.ld` | Where the image sits in memory |
