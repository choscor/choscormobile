<h1 align="center">
  <img src=".github/images/icon.svg" alt="ChoscorMobile dog icon" width="128">
  <br>ChoscorMobile
</h1>
<p align="center">
  An operating system for phones, written from scratch in Rust.
  <br />
  <a href="#how-we-build-it">How we build it</a>
  ·
  <a href="#status">Status</a>
  ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

ChoscorMobile has its own microkernel and its own app framework. We want to know whether a phone
can run on a system small enough for one person to read, with its main security rules proved by
machine. It targets the hardware that Android phones are built on, and we have no plans for
desktops or servers.

## How we build it

The kernel handles memory, processes, messages and time. Drivers and services run as ordinary
processes, which keeps their bugs out of the kernel. A process starts with a list of things it may
use. It gets more only if another process passes them on, and the kernel refuses everything else.

The kernel uses no third-party packages. Apps are written in [Luau](https://luau.org/) with a
declarative UI framework inspired by SwiftUI. The Luau engine is C++, and the plan is to run a
separate copy of it inside each app's process.

AI writes all of our code, and one maintainer directs it. An AI reads a comment or a design
document as fact, and no tool can check whether it is still true. So `./check.sh` rejects code
comments, and any document outside a short list. What the system does is written in code and tests,
and some of the kernel's rules also have formal proofs.

## Status

ChoscorMobile runs in a simulator. It has never run on a real phone, and it has no SMS, Wi-Fi or
Bluetooth yet. Apps run on a computer for now, because the kernel can't host them yet.

Every boot test starts hostile processes that try to read or change memory that isn't theirs, and
fails if one succeeds. Proofs cover the messaging rules and the code that
carries them out, and the code for page tables and memory ownership within fixed limits. The assembly and unsafe Rust are tested but not
proved. [CONTRIBUTING.md](CONTRIBUTING.md#tested-and-proved) lists what each proof leaves out.

If you find a bug, please [open an issue](https://github.com/choscor/choscormobile/issues). We
don't accept external pull requests.

## Licence

ChoscorMobile is open source under the [Apache License 2.0](LICENSE). The Luau engine and
the fonts keep their own licences, listed in [NOTICE](NOTICE).

SwiftUI is a trademark of Apple Inc., which has no connection to this project.
