---
name: verify-kernel-rules
description: Prove and test the kernel's own rules, such as access rights, memory ownership, page tables and messages. Use when adding or changing anything in kcore, adding a kernel call or kernel object, or changing an invariant or a Kani proof.
---

# Verify kernel rules

Rules live in `kcore`, which allows no unsafe code. If `kcore` is missing from your branch, no kernel rule can be verified there: say so and stop.

| Look for | In |
|---|---|
| The rules, as code that runs | `System::violation` in `kcore/src/invariants.rs`, `FramePool::is_consistent` in `kcore/src/frames.rs` |
| Kani proofs, one per rule | `kcore/src/proofs.rs` |
| Every state of a small system | `kcore/tests/every_*_state.rs` |

For each changed operation:

1. Write the rule before the code, as an invariant or as a comparison of the state before and after.
2. Add the operation to the steps taken in `kcore/tests/every_*_state.rs`. A new kernel call missing there is untested.
3. Add a proof named after the rule in plain words. Start from any valid state, not from a new system. Add a `kani::cover!` for each outcome that matters.
4. Run both:
   ```sh
   cargo test --release --locked -p choscormobile-kcore --target host-tuple
   .claude/skills/proof-status/scripts/evidence.sh proofs PART_OF_THE_PROOF_NAME
   ```
5. Use `plant-a-fault` on the line that enforces the rule, once with each command.

**Pass:** both commands exit with 0, your proof is listed as `BOUNDED` with all covers reached, and both trials say `CAUGHT`.

When a proof fails:

- `unwinding assertion`: the loop limit is too low, so the result says nothing about the rule. Comparing arrays loops once per byte.
- A failed assertion: get the failing input with `cargo kani -p choscormobile-kcore --harness NAME -Z concrete-playback --concrete-playback=print`, and replay it as a normal test. If the test passes, suspect the harness or Kani. Report the proof as failed until it is explained.
- Never fix a proof by adding `kani::assume`, lowering a size or removing an assertion, unless you report the weaker claim.

A bounded loop in a proof doesn't show that a kernel call is fast enough, or that timing leaks nothing. No check covers either.
