#!/usr/bin/env bash
# Build ChoscorMobile and boot it in a simulated ARM64 machine (QEMU).
# Works with the old bash 3.2 that macOS ships.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

TARGET=aarch64-unknown-none-softfloat
IMAGE=target/$TARGET/release/kernel
RESULTS=target/metrics.tsv
PREVIOUS=target/metrics-previous.tsv
BOOT_TIMEOUT=30 # seconds
BOARD='qemu-virt cortex-a76'
TIMED_BOOTS=${TIMED_BOOTS:-100}

usage() {
    cat <<'EOF'
Usage: ./sim.sh [command] [--yes]

  run     Install what is missing, build, and boot in the emulator (default)
  test    The same, but fail unless the system reports a good boot
  measure Report the kernel's size and boot speed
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
# Any arguments are passed on to QEMU.
emulate() {
    exec qemu-system-aarch64 -machine virt -cpu cortex-a76 -smp 1 -m 512M \
        -nic none -display none -monitor none -serial stdio -no-reboot \
        -kernel "$IMAGE" "$@"
}

# boot_logged LOG [QEMU options]: boot into a log file and fail unless the system
# reports a good boot and powers off in time.
boot_logged() {
    local log=$1 pid waited=0 status=0
    shift
    (emulate "$@") >"$log" 2>&1 </dev/null &
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    while kill -0 "$pid" 2>/dev/null; do
        if [ "$waited" -ge $((BOOT_TIMEOUT * 10)) ]; then
            cat "$log"
            die "boot FAILED: no power-off within $BOOT_TIMEOUT seconds"
        fi
        sleep 0.1
        waited=$((waited + 1))
    done
    wait "$pid" || status=$?
    trap - EXIT
    if [ "$status" != 0 ] || ! tr -d '\r' <"$log" | grep -qx 'BOOT OK'; then
        cat "$log"
        die "boot FAILED: no \"BOOT OK\" line, or a bad emulator exit status ($status)"
    fi
}

boot_test() {
    boot_logged target/boot-test.log
    cat target/boot-test.log
    say 'Boot test passed'
}

# metric LOG NAME: the number the kernel reported as "METRIC NAME <number>".
metric() {
    local value
    value=$(tr -d '\r' <"$1" | awk -v name="$2" '$1 == "METRIC" && $2 == name { print $3 }')
    case $value in '' | *[!0-9]*) die "the kernel did not report a number for $2" ;; esac
    printf '%s\n' "$value"
}

# code_lines PATTERN: lines in matching kernel files, without blanks and comments.
code_lines() {
    find kernel/src -name "$1" -exec cat {} + | grep -cvE '^[[:space:]]*(//.*)?$' || true
}

# Lines that are inside an `unsafe { ... }` block, counted the same way.
unsafe_lines() {
    find kernel/src -name '*.rs' -exec cat {} + | awk '
        { sub(/^[[:space:]]*\/\/.*/, "") }
        /^[[:space:]]*$/ { next }
        {
            code = $0
            if (!depth) {
                start = index(code, "unsafe {")
                if (!start) next
                code = substr(code, start)
            }
            lines++
            depth += gsub(/{/, "", code) - gsub(/}/, "", code)
        }
        END { print lines + 0 }'
}

# percentile P: from sorted numbers, one per line, the one that P% are at or below.
percentile() {
    awk -v p="$1" '{ v[NR] = $1 } END { i = int((NR * p + 99) / 100); print v[i] }'
}

# record NAME VALUE UNIT: add a line to the results file.
record() { printf '%s\t%s\t%s\n' "$1" "$2" "$3" >>"$RESULTS"; }

# change NAME VALUE: the difference from the previous run. Timings are left out
# because they vary by themselves.
change() {
    case $1 in emulated_*) return ;; esac
    [ -f "$PREVIOUS" ] || return 0
    awk -F '\t' -v name="$1" -v value="$2" \
        '$1 == name && $2 != value { printf "  (%+d since last run)", value - $2 }' "$PREVIOUS"
}

# result NAME LABEL VALUE UNIT: show a result and record it.
result() {
    printf '  %-34s %10s  %s%s\n' "$2" "$3" "$4" "$(change "$1" "$3")"
    record "$1" "$3" "$4"
}

commit() {
    local id
    id=$(git rev-parse --short=12 HEAD 2>/dev/null) || { echo unknown; return; }
    [ -z "$(git status --porcelain 2>/dev/null)" ] || id="$id+changes"
    echo "$id"
}

measure() {
    local counted=target/measure-counted.log timed=target/measure-timed.log
    local value times='' rust asm sorted
    case $TIMED_BOOTS in '' | 0* | *[!0-9]*) die 'TIMED_BOOTS must be a whole number above 0' ;; esac

    # With -icount shift=0 the emulated clock advances exactly 1 ns for each
    # instruction, so "nanoseconds" are instructions and do not vary between runs.
    say 'Booting once, counting instructions'
    boot_logged "$counted" -icount shift=0,sleep=off
    say "Booting $TIMED_BOOTS times, timing each"
    for _ in $(seq "$TIMED_BOOTS"); do
        boot_logged "$timed"
        value=$(metric "$timed" boot_ns)
        times="$times$((value / 1000))
"
    done
    sorted=$(printf '%s' "$times" | sort -n)
    rust=$(code_lines '*.rs')
    asm=$(code_lines '*.s')

    [ ! -f "$RESULTS" ] || mv "$RESULTS" "$PREVIOUS"
    printf 'name\tvalue\tunit\n' >"$RESULTS"
    record commit "$(commit)" text
    record board "$BOARD" text
    record emulated yes text
    record emulator "$(qemu-system-aarch64 --version | sed -n 1p)" text
    record rust "$RUST_VERSION" text

    printf '\nRepeatable: compare these between versions\n'
    result kernel_lines 'Kernel code, total' $((rust + asm)) lines
    result kernel_unsafe_lines '  of which in unsafe blocks' "$(unsafe_lines)" lines
    result kernel_asm_lines '  of which assembly files' "$asm" lines
    result loaded_bytes 'Image size' "$(metric "$counted" loaded_bytes)" bytes
    result memory_bytes 'Memory used, with stack' "$(metric "$counted" memory_bytes)" bytes
    result boot_instructions 'Boot, kernel entry to ready' "$(metric "$counted" boot_ns)" instructions

    printf '\nBoot time on this computer only: NOT a prediction of phone speed\n'
    result emulated_boot_median 'Median' "$(echo "$sorted" | percentile 50)" microseconds
    result emulated_boot_p99 '99th percentile' "$(echo "$sorted" | percentile 99)" microseconds
    result emulated_boot_worst 'Worst' "$(echo "$sorted" | percentile 100)" microseconds
    result emulated_boot_samples 'Samples' "$TIMED_BOOTS" boots
    cat <<EOF

Not measurable yet, because the feature does not exist:
  message round trip, longest kernel lock, app start, touch to screen,
  dropped frames, idle wake-ups
Needs a real phone: processor cycles, real boot time, battery use, heat

Saved to $RESULTS
EOF
}

COMMAND=
ASSUME_YES=0
for arg in "$@"; do
    case $arg in
        --yes) ASSUME_YES=1 ;;
        -h | --help | help) usage; exit ;;
        run | test | measure | setup) [ -z "$COMMAND" ] || die 'give one command'; COMMAND=$arg ;;
        *) usage >&2; exit 2 ;;
    esac
done

setup
case ${COMMAND:-run} in
    setup) say 'Everything is installed. Start with ./sim.sh' ;;
    test) build; boot_test ;;
    measure) build; measure ;;
    run) build; say 'Booting (Ctrl-C stops it)'; emulate ;;
esac
