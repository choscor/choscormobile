---
name: verify-kernel-rules
description: Prove and test the kernel's own rules, such as access rights, memory ownership, page tables and messages. Use when adding or changing anything in kcore, adding a kernel call or kernel object, or changing an invariant, a Verus proof in proofs/ or a Kani proof.
---

# Verify kernel rules

Rules live in `kcore`, which allows no unsafe code. If `kcore` is missing from your branch, no kernel rule can be verified there: say so and stop.

| Look for | In |
|---|---|
| The rules, as code that runs | `System::violation` in `kcore/src/invariants.rs`, `FramePool::is_consistent` in `kcore/src/frames.rs` |
| Verus proofs of memory ownership | `kcore/src/ownership.rs`, and the `ensures` in `kcore/src/frames.rs` |
| Verus proofs of what each process reaches through its page tables | The `ensures` in `kcore/src/spaces.rs`, the lemmas in `kcore/src/spaces/apart.rs`, and the bits of an entry in `kcore/src/words.rs` |
| Kani proofs, for the kernel's own page tables and the small case of memory ownership | `kcore/src/proofs.rs` |
| Verus proofs of the messaging design, for any number of processes | `proofs/messaging.rs` |
| The only way for the kernel to change messages and rights, proved to refuse a step at the wrong moment | `kcore/src/guarded.rs` |
| Verus proofs that the messaging code follows that design | `kcore/src/system.rs`, `kcore/src/queue.rs`, with their meaning in `kcore/src/model.rs` |
| Verus proofs of deadlines and notices | `kcore/src/waits.rs` |
| Verus proofs that no process is on two cores | `kcore/src/cores.rs` |
| Verus proofs of the order in which cores get the kernel's lock, for any number of cores | `proofs/turns.rs` |
| The lock's real code in every order of steps, with late memory writes | `lock/tests/every_order.rs` |
| Every state of a small system | `kcore/tests/every_*_state.rs` |

For each changed operation:

1. Write the rule before the code, as an invariant or as a comparison of the state before and after.
2. Add the operation to the steps taken in `kcore/tests/every_*_state.rs`. A new kernel call missing there is untested.
3. For memory ownership, give the function in `kcore/src/frames.rs` an `ensures` and prove it with the lemmas in `kcore/src/ownership.rs`. For deadlines and notices, do the same in `kcore/src/waits.rs`. For the page tables of a process, do the same in `kcore/src/spaces.rs`, with the lemmas in `kcore/src/spaces/apart.rs`, and say what every other process still reaches. For the kernel's own page tables, add a Kani proof named after the rule in plain words. Start from any valid state, not from a new system. Add a `kani::cover!` for each outcome that matters. Don't use Kani for messages and processes: Kani 0.69.0 misreads arrays of processes at an unknown index, so `every_valid_state.rs` is the check there.
4. For messages, rights and process states, make the same change in `proofs/messaging.rs`, with a lemma that the system stays valid. Then give the function in `kcore/src/system.rs` an `ensures` that its result equals that step, give it a function in `kcore/src/guarded.rs` that checks its `requires` while the kernel runs, and say there what gets delivered and which processes stay unchanged.
5. Run the tests, and the proofs you touched:
   ```sh
   cargo test --release --locked --manifest-path kcore/Cargo.toml --target host-tuple
   .claude/skills/proof-status/scripts/evidence.sh design
   .claude/skills/proof-status/scripts/evidence.sh proofs PART_OF_THE_PROOF_NAME
   ```
6. Use `plant-a-fault` once with each command you ran, on the line that enforces the rule in the file that command checks: `kcore/src` for tests, Kani and the Verus code proofs, `proofs` for the design.

**Pass:** every command exits with 0, each proof is listed as `DESIGN` or `PROVED`, or as `BOUNDED` with all covers reached, and every trial says `CAUGHT`. For messages say "the messaging code is proved to follow the design and to refuse a step at the wrong moment, and it is tested in every valid state of a small system".

When a proof fails:

- `unwinding assertion`: the loop limit is too low, so the result says nothing about the rule. Comparing arrays loops once per byte.
- A failed assertion: get the failing input with `cargo kani --manifest-path kcore/Cargo.toml --harness NAME -Z concrete-playback --concrete-playback=print`, and replay it as a normal test. If the test passes, suspect the harness or Kani. Report the proof as failed until it is explained.
- `VACUOUS` from Verus: the lemma's conditions contradict each other. Check for `Map` where `IMap` is meant: a `Map` is finite, so it can't hold every process.
- Never fix a proof by adding `kani::assume`, `requires` or `assume`, lowering a size or removing an assertion, unless you report the weaker claim.

A bounded loop in a proof doesn't show that a kernel call is fast enough, or that timing leaks nothing. No check covers either.
