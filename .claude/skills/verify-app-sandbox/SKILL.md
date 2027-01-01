---
name: verify-app-sandbox
description: Check that a Luau app can't escape its limits or reach what it wasn't given. Use when changing the Luau engine or its version, its C++ or Rust wrapper, what apps can call, memory or step limits, module loading, permissions, or the messages apps send to the screen.
---

# Verify the app sandbox

The engine is C++ and nothing about it is proved. If the `luau` crate is missing from your branch, say that no sandbox exists there and stop.

1. Run the hostile apps:
   ```sh
   git submodule update --init
   cargo test --release --locked --manifest-path luau/Cargo.toml --target host-tuple
   cargo test --release --locked --manifest-path ui/Cargo.toml --target host-tuple
   cargo test --release --locked --manifest-path apphost/Cargo.toml --target host-tuple
   ```
2. For everything newly reachable from an app, add a hostile test in `luau/tests/engine.rs`, or in `luau/tests/compile.rs` if it is about source: wrong types, huge sizes, endless work, a call from inside a callback, and use after the app was stopped.
3. Use `plant-a-fault` on each limit in `luau/src/shim.cpp` that your change touches. For example:
   ```sh
   .claude/skills/plant-a-fault/scripts/plant.sh luau/src/shim.cpp \
       's/^    luaL_sandbox(state);//' 'test .*FAILED' \
       cargo test --release --locked --manifest-path luau/Cargo.toml --target host-tuple
   ```

**Pass:** all three test commands exit with 0, and every limit you touched is `CAUGHT`.

Check by reading, and quote the line you found:

- The phone only loads bytecode that was built into the system or that the app's own process compiled from source. Luau trusts bytecode, so bytecode from an app package is an escape.
- No machine code is generated: `git grep -n -i codegen -- luau` finds nothing that turns it on.
- C++ code that runs inside an engine call doesn't hold a Rust or C++ object that an engine error would skip cleaning up.

Say which wall you tested. These tests cover the engine's limits on a computer. The stronger wall is the process, and it counts only for apps that run as their own process under our kernel, which `./sim.sh test` must show.
