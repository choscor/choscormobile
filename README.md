<h1 align="center">
  <img src=".github/images/icon.svg" alt="ChoscorMobile dog icon" width="128">
  <br>ChoscorMobile
</h1>
<p align="center">
  <strong>A phone operating system small enough to check, and built to be checked.</strong>
  <br />
  <a href="#why-another-os">Why</a>
  ·
  <a href="#what-works-today">What works</a>
  ·
  <a href="#try-it">Try it</a>
  ·
  <a href="#write-an-app">Write an app</a>
  ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

ChoscorMobile is a mobile OS written from scratch in Rust: our own microkernel, our own
system libraries and our own way to build apps. It is for phones only, and it is designed to be
small, compact and highly secure. Every line of our own code is written by AI, so nothing here
asks for your trust. It gives you commands to run instead.

> **Early stage.** Today it runs in a simulator, not on a phone. See
> [what works and what doesn't](#what-works-today).

## Why another OS

A phone holds your messages, your photos, your money and your location. The systems that
guard them have grown to many millions of lines, more than anyone can read, let alone prove.

We start from the other end. What if the part you must trust were small enough to examine in
full? What if it came with proofs where proofs are possible, attacks where they aren't, and a
plain list of what is still missing?

## What we believe

**Small is a security feature.** The kernel handles memory, processes, messages and time.
Everything else, drivers included, belongs in an ordinary process with no special power. Even
the serial console is one.

**Nothing is allowed by default.** A process can use only what it was explicitly given. It has
no global names to guess and no administrator account to steal.

**Mobile only.** Leaving out desktops and servers leaves out their code, their settings and
their ways in.

**Rust all the way down.** The kernel uses no outside packages, and its handwritten assembly
stays in a few small files. The one large exception is the C++ [Luau](https://luau.org/) engine
that runs apps. It is meant to live locked inside each app's own sandbox.

**Proof over promise.** We prove what we can, test what we can't, and say which is which. A
test that has never caught a fault proves little, so we also break the code on purpose to see
whether the checks notice.

**The source code is the source of truth.** This repository is developed 100% by AI, and an AI
believes what it reads. Code can be compiled, tested and proved. A comment can't: it can
quietly become false, and the next reader will build on it. So there are no comments in our
code and no folder of loose documents, and an automatic check rejects both. This README is one
of the few exceptions, so when it disagrees with the code, believe the code.

## What works today

| | Status |
|---|---|
| Microkernel: isolated processes, messages, rights, memory quotas, restarting crashed services | Runs in the simulator |
| Attacks from hostile processes on the kernel and on each other | Tested on every boot |
| Messaging rules | The design is proved, for any number of processes. The code is checked separately, at a small fixed size |
| Page tables and memory ownership | Proved on the code, within fixed limits |
| Assembly and other unsafe kernel code | Tested, not proved |
| Luau apps with our own layout, text and drawing | Run on your computer, not on our kernel yet |
| Display and touch in the simulator | Not yet |
| Real phones | Not yet |
| SMS, Wi-Fi and Bluetooth | Not yet |

Don't take the table's word for it. This runs the tests, the simulator and every proof, and
then lists what is proved, tested, assumed or missing. It needs 64-bit Intel or AMD Linux, and
the first line installs the proof tools:

```sh
./prove.sh
.claude/skills/proof-status/scripts/evidence.sh all
```

Proofs have limits. Ours assume that the processor, the compiler and the proof tools are
correct, and no tool yet checks that the proved messaging design matches the code.
[CONTRIBUTING.md](CONTRIBUTING.md#tested-and-proved) explains what each one covers.

## Try it

```sh
git clone https://github.com/choscor/choscormobile.git
cd choscormobile
./sim.sh
```

This boots the real kernel in [QEMU](https://www.qemu.org/), an emulator. The first run offers
to install what is missing. Then you can watch hostile processes try to break out
(shortened here):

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

It is tested on Ubuntu and on Macs with Apple silicon, where one timing check still fails on some
runs. See [supported computers](CONTRIBUTING.md#supported-computers).

## Write an app

Apps are written in Luau, a small and fast scripting language with types. You describe the
screen, and it redraws when the state it reads changes. The style is inspired by SwiftUI; the
framework is our own. This is a complete app:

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

It prints an address to open in your browser. The browser only shows the picture and passes on
touches: our own Rust code does the layout, the text and the drawing. Controls start plain,
without a built-in look, so the style is yours. [`apps/`](apps) has more examples, and
[CONTRIBUTING.md](CONTRIBUTING.md#write-and-style-apps) shows how styling works.

## Where it is going

The first goal is a working prototype: apps running on our kernel, then the system running on
specific phone models that started life with Android. After that come the things that make a
phone a phone: SMS, starting with Vietnam, then Wi-Fi and Bluetooth.

## Take part

Read the code, run the checks, and try to prove us wrong. If you can break a claim made here,
[create an issue](https://github.com/choscor/choscormobile/issues): it is the most useful thing
you can send. Bug reports and suggestions are welcome too. We don't accept external pull
requests, because all our code is written by AI under one maintainer's direction.
[CONTRIBUTING.md](CONTRIBUTING.md) has the policy, the checks and a map of the code.

## Licence

ChoscorMobile is open source under the [Apache License 2.0](LICENSE). The Luau engine and
the fonts keep their own licences, listed in [NOTICE](NOTICE).

SwiftUI is a trademark of Apple Inc. and Android is a trademark of Google LLC. This project is
not affiliated with either company.
