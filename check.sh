#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

export PATH="$PATH:${CARGO_HOME:-$HOME/.cargo}/bin"
command -v rustup >/dev/null 2>&1 || { echo 'error: rustup is missing. Run ./sim.sh setup first.' >&2; exit 1; }
rustup toolchain install --no-self-update >/dev/null 2>&1 || { echo 'error: cannot install the Rust version in rust-toolchain.toml' >&2; exit 1; }
exec cargo run --quiet --locked --target host-tuple --target-dir target/check \
    --manifest-path tools/check/Cargo.toml -- "$@"
