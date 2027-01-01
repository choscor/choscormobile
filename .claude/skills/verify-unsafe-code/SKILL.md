---
name: verify-unsafe-code
description: Check unsafe Rust, inline assembly and .s files in the kernel. Use when adding or changing an unsafe block, asm!, a register or system-register access, startup, exception or process-switching code, cache or address-entry clearing, or a linker script.
---

# Verify unsafe code

No proof covers this code. Kani, Verus and Miri can't run our assembly, so the evidence is small size, tests in the simulator, and planted faults.

1. Move every decision out. Address arithmetic, permission bits and limits belong in `kcore`, where `verify-kernel-rules` applies. Leave only the access itself.
2. If pointer code can run on a computer, give it a Kani proof with any index and any length. Kani doesn't find data races.
3. For each `asm!`, compare the instructions with the operands. Every register written is an output or a clobber. `nomem` only if no memory is touched, including by page-table or cache instructions. `nostack` only if `sp` is unused.
4. Run both:
   ```sh
   ./check.sh
   ./sim.sh test
   ```
5. Use `plant-a-fault` on each line you added, with `./sim.sh test`. Delete the line, or replace an assembly instruction with `nop`.

**Pass:** both commands exit with 0, and every added line is either `CAUGHT` or reported as assumed, by file and line.

The simulator can't show these, so a `MISSED` there is expected and the line stays assumed:

- **Missing cache cleaning and barriers.** The simulator has no caches and runs one processor.
- **Missing address-entry clearing (`tlbi`).** The simulator clears entries by itself when the address space changes. At most, `./sim.sh test` can show that the instruction ran. Its effect stays assumed.
- **Other starting levels.** `sim.sh` starts at EL1 only. Some phones start at EL2.

A missing register in save or restore code is different: a test can find it. Add one that gives every register its own value in two processes.
