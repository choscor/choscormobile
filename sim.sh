#!/usr/bin/env bash
# Build ChoscorMobile and boot it in a simulated ARM64 machine (QEMU).
# Works with the old bash 3.2 that macOS ships.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

TARGET=aarch64-unknown-none-softfloat
IMAGE=target/$TARGET/release/kernel
TEST_TIMEOUT=30 # seconds

usage() {
    cat <<'EOF'
Usage: ./sim.sh [command] [--yes]

  run     Install what is missing, build, and boot in the emulator (default)
  test    The same, but fail unless the system reports a good boot
  setup   Only install what is missing

  --yes   Install without asking first
EOF
}

say() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

confirm() {
    [ "$ASSUME_YES" = 1 ] && return
    [ -t 0 ] || die "$1 is missing. Run again with --yes to install it."
    printf '%s is missing. Install it with:\n    %s\nContinue? [y/N] ' "$1" "$2"
    read -r answer
    case $answer in y | Y | yes) ;; *) die "$1 is required." ;; esac
}

install_qemu() {
    local cmd sudo=''
    [ "$(id -u)" = 0 ] || sudo='sudo '
    if have brew; then cmd='brew install qemu'
    elif have apt-get; then cmd="${sudo}apt-get update && ${sudo}apt-get install -y --no-install-recommends qemu-system-arm"
    elif have dnf; then cmd="${sudo}dnf install -y qemu-system-aarch64"
    elif have pacman; then cmd="${sudo}pacman -S --needed --noconfirm qemu-system-aarch64"
    else die 'install QEMU (qemu-system-aarch64) yourself, then run this again.'
    fi
    confirm 'QEMU, the emulator,' "$cmd"
    bash -c "$cmd"
}

install_rustup() {
    local cmd="curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none"
    have curl || die 'install curl, then run this again.'
    confirm "rustup, Rust's installer," "$cmd"
    bash -o pipefail -c "$cmd"
}

setup() {
    case $(uname -s) in
        Linux | Darwin) ;;
        *) die 'supported on Linux and macOS. On Windows, run this inside WSL2.' ;;
    esac

    have qemu-system-aarch64 || install_qemu
    have qemu-system-aarch64 || die 'QEMU was installed but qemu-system-aarch64 is not on your PATH.'

    # rustup may be installed without this shell knowing about it yet.
    export PATH="$PATH:${CARGO_HOME:-$HOME/.cargo}/bin"
    have rustup || install_rustup
    have rustup || die 'rustup was installed but is not on your PATH.'

    # A cargo from elsewhere (apt, Homebrew) ignores rust-toolchain.toml, so
    # everything below goes through `rustup run` with the pinned version.
    RUST_VERSION=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
    if ! rustup target list --toolchain "$RUST_VERSION" --installed 2>/dev/null | grep -qx "$TARGET"; then
        say "Installing Rust $RUST_VERSION for ARM64"
        rustup toolchain install "$RUST_VERSION" --profile minimal \
            --component clippy --component rustfmt --target "$TARGET"
    fi
}

build() {
    say 'Building'
    rustup run "$RUST_VERSION" cargo build --release --locked
}

# A generic ARM64 board with one Cortex-A76 (a 2018 phone core), 512 MiB of RAM,
# no network, and its serial port connected to this terminal.
emulate() {
    exec qemu-system-aarch64 -machine virt -cpu cortex-a76 -smp 1 -m 512M \
        -nic none -display none -monitor none -serial stdio -no-reboot \
        -kernel "$IMAGE"
}

boot_test() {
    local log=target/boot-test.log pid waited=0 status=0
    (emulate) >"$log" 2>&1 </dev/null &
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    while kill -0 "$pid" 2>/dev/null; do
        if [ "$waited" -ge "$TEST_TIMEOUT" ]; then
            cat "$log"
            die "boot test FAILED: no power-off within $TEST_TIMEOUT seconds"
        fi
        sleep 1
        waited=$((waited + 1))
    done
    wait "$pid" || status=$?
    trap - EXIT
    cat "$log"
    [ "$status" = 0 ] || die "boot test FAILED: the emulator exited with status $status"
    tr -d '\r' <"$log" | grep -qx 'BOOT OK' || die 'boot test FAILED: no "BOOT OK" line'
    say 'Boot test passed'
}

COMMAND=
ASSUME_YES=0
for arg in "$@"; do
    case $arg in
        --yes) ASSUME_YES=1 ;;
        -h | --help | help) usage; exit ;;
        run | test | setup) [ -z "$COMMAND" ] || die 'give one command'; COMMAND=$arg ;;
        *) usage >&2; exit 2 ;;
    esac
done

setup
case ${COMMAND:-run} in
    setup) say 'Everything is installed. Start with ./sim.sh' ;;
    test) build; boot_test ;;
    run) build; say 'Booting (Ctrl-C stops it)'; emulate ;;
esac
