---
name: verify-protocol
description: Check a protocol or state machine in every order of events, including crashes. Use when designing or changing something with steps that can interleave or be interrupted, such as driver restart, system update, removing access, sleep and wake, SMS delivery, or Wi-Fi and Bluetooth connections.
---

# Verify a protocol

Check the code that ships, not a separate model of it. No TLA+ model or runner exists in this repository.

1. Write the protocol as a plain Rust value and a function from one state and one event to the next. No clock, no input or output, no unsafe code. Make the state `Clone + Eq + Hash`.
2. List the events, and include the bad ones: either side stops, a message is lost, repeated or late, power fails between any two steps, access is removed half way.
3. Write what must never happen as a function that returns the violated rule.
4. Write a test that starts from every starting state, applies every event to every new state until none is left, and checks the rules after each step. Follow `kcore/tests/every_reachable_state.rs`.
5. In the same test, assert that every state name and every result was reached. Without this, a protocol that does nothing passes.
6. Assert that from every state some sequence of events without faults leads to a finished state. Without this, a protocol that gets stuck passes.
7. Run it:
   ```sh
   cargo test --release --locked --manifest-path FOLDER/Cargo.toml --target host-tuple
   ```
8. Use `plant-a-fault` to remove one guard at a time.

**Pass:** the test ends by itself with exit status 0, steps 5 and 6 are assertions in it, and every removed guard is `CAUGHT`.

Report the result as tested in every order for the sizes used, such as "two drivers and one client". It isn't proved for more. If the states don't run out within a minute, reduce the sizes and say so; don't stop the search early.
