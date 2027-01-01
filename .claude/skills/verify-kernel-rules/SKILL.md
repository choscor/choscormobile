---
name: verify-kernel-rules
description: Prove and test the kernel's own rules, such as access rights, memory ownership, page tables and messages. Use when adding or changing anything in kcore, adding a kernel call or kernel object, or changing an invariant, a Verus proof in proofs/ or a Kani proof.
---

# Verify kernel rules

Rules live in `kcore`, which allows no unsafe code. If `kcore` is missing from your branch, no kernel rule can be verified there: say so and stop.

| Look for | In |
|---|---|
| The rules, as code that runs | `System::violation` in `kcore/src/invariants.rs`, `FramePool::is_consistent` in `kcore/src/frames.rs` |
| Kani proofs, for page tables and memory ownership | `kcore/src/proofs.rs` |
| Verus proofs of the messaging design, for any number of processes | `proofs/messaging.rs` |
| Every state of a small system | `kcore/tests/every_*_state.rs` |

For each changed operation:

1. Write the rule before the code, as an invariant or as a comparison of the state before and after.
2. Add the operation to the steps taken in `kcore/tests/every_*_state.rs`. A new kernel call missing there is untested.
3. For page tables and memory ownership, add a proof named after the rule in plain words. Start from any valid state, not from a new system. Add a `kani::cover!` for each outcome that matters. Don't use Kani for messages and processes: Kani 0.69.0 misreads arrays of processes at an unknown index, so `every_valid_state.rs` is the check there.
4. For messages, rights and process states, make the same change in `proofs/messaging.rs`, with a lemma that the system stays valid. Then compare it with `kcore/src/system.rs` branch by branch, because no tool does.
5. Run the tests, and the proofs you touched:
   ```sh
   cargo test --release --locked --manifest-path kcore/Cargo.toml --target host-tuple
   .claude/skills/proof-status/scripts/evidence.sh design
   .claude/skills/proof-status/scripts/evidence.sh proofs PART_OF_THE_PROOF_NAME
   ```
6. Use `plant-a-fault` once with each command you ran, on the line that enforces the rule in the file that command checks: `kcore/src` for tests and Kani, `proofs` for Verus.

**Pass:** every command exits with 0, each proof is listed as `DESIGN`, or as `BOUNDED` with all covers reached, and every trial says `CAUGHT`. For messages say "the design is proved, and the code is tested in every valid state of a small system".

When a proof fails:

- `unwinding assertion`: the loop limit is too low, so the result says nothing about the rule. Comparing arrays loops once per byte.
- A failed assertion: get the failing input with `cargo kani --manifest-path kcore/Cargo.toml --harness NAME -Z concrete-playback --concrete-playback=print`, and replay it as a normal test. If the test passes, suspect the harness or Kani. Report the proof as failed until it is explained.
- `VACUOUS` from Verus: the lemma's conditions contradict each other. Check for `Map` where `IMap` is meant: a `Map` is finite, so it can't hold every process.
- Never fix a proof by adding `kani::assume`, `requires` or `assume`, lowering a size or removing an assertion, unless you report the weaker claim.

A bounded loop in a proof doesn't show that a kernel call is fast enough, or that timing leaks nothing. No check covers either.
