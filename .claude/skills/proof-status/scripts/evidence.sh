#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

KANI_VERSION=0.69.0
CORE=kcore
HOST_CRATES='kcore luau ui apphost'

package_in() { sed -n '/^name = /{s/^name = "\(.*\)"$/\1/p;q;}' "$1/Cargo.toml"; }
LOGS=target/evidence
failed=0

usage() {
    cat >&2 <<'EOF'
Usage: evidence.sh fast | all | proofs [HARNESS...]

  fast    tests, simulator and trusted code; proofs are reported as not run
  all     fast, then every proof (minutes)
  proofs  only the proofs, or only those whose name contains HARNESS

Exits with 0 only if nothing is FAILED, VACUOUS or UNKNOWN.
EOF
    exit 2
}

line() { printf '%-9s%s\n' "$1" "$2"; }
bad() { line "$1" "$2"; failed=1; }
sources() { git ls-files --cached --others --exclude-standard -- "$@"; }

proofs() {
    local log=$LOGS/kani.log filters=() name status=0
    if [ -z "$(sources "$CORE/src/*.rs" | xargs grep -l 'kani::proof' 2>/dev/null)" ]; then
        line NONE 'no Kani proof exists'
        return
    fi
    if [[ $(cargo kani --version 2>/dev/null) != *" $KANI_VERSION "* ]]; then
        bad UNKNOWN "proofs not run: needs Kani $KANI_VERSION. cargo install --locked kani-verifier --version $KANI_VERSION && cargo kani setup"
        return
    fi
    for name in "$@"; do filters+=(--harness "$name"); done
    cargo kani -p "$(package_in "$CORE")" --output-format terse -j "$(getconf _NPROCESSORS_ONLN)" \
        ${filters[@]+"${filters[@]}"} >"$log" 2>&1 || status=$?
    awk '
        { thread = "" }
        match($0, /^Thread [0-9]+: /) { thread = substr($0, 1, RLENGTH); $0 = substr($0, RLENGTH + 1) }
        /^Checking harness / { name = $3; sub(/\.\.\.$/, "", name); running[thread] = name; covers[name] = "no cover"; open[name] = 1 }
        / cover properties satisfied/ { covers[running[thread]] = $2 " of " $4 " covers"; short[running[thread]] = $2 != $4 }
        /^VERIFICATION:- / {
            name = running[thread]; delete open[name]
            word = $2 != "SUCCESSFUL" ? "FAILED" : short[name] ? "VACUOUS" : "BOUNDED"
            printf "%-9s%s (%s)\n", word, name, covers[name]
        }
        END { for (name in open) printf "%-9s%s (no result)\n", "UNKNOWN", name }
    ' "$log" | sort | tee "$LOGS/kani.txt"
    if [ ! -s "$LOGS/kani.txt" ]; then
        bad UNKNOWN "Kani gave no result, see $log"
    elif [ "$status" != 0 ] || grep -qvE '^BOUNDED' "$LOGS/kani.txt"; then
        failed=1
        line '' "details: $log"
    fi
    [ "$#" = 0 ] || line PARTIAL "only proofs matching: $*"
    sources "$CORE/src/*.rs" | xargs grep -l 'kani::proof' |
        xargs sed -n 's/^const \([A-Z_]*\): usize = \([0-9]*\);$/\1=\2/p' | paste -sd ' ' - |
        while read -r sizes; do line SIZES "BOUNDED holds only for $sizes"; done
}

tests() {
    local log=$LOGS/tests.log crate packages=()
    for crate in $HOST_CRATES; do
        if [ -f "$crate/Cargo.toml" ]; then packages+=(-p "$(package_in "$crate")"); else line NONE "no $crate crate exists"; fi
    done
    [ "${#packages[@]}" != 0 ] || return 0
    if cargo test --release --locked "${packages[@]}" --target host-tuple >"$log" 2>&1; then
        awk '/^ +Running / { crate = $NF; gsub(/.*\/|-[0-9a-f]+\)$/, "", crate) }
             /^test .* \.\.\. ok$/ { printf "%-9s%s: %s\n", "TESTED", crate, $2 }' "$log"
        ! grep -E '^test .* \.\.\. ignored' "$log" || bad UNKNOWN 'some tests are ignored'
    else
        bad FAILED "tests, see $log"
    fi
}

simulator() {
    local log=$LOGS/simulator.log
    if ./sim.sh test >"$log" 2>&1; then
        line TESTED "simulator boots and passes $(grep -cE '^  ok ' "$log" || true) checks"
    else
        bad FAILED "simulator, see $log"
    fi
}

trusted() {
    local file count
    while read -r file; do
        count=$(grep -cE '\bunsafe\b' "$file" || true)
        [ "$count" = 0 ] || line ASSUMED "$file: $count lines with unsafe"
    done < <(sources "kernel/*.rs" "$CORE/*.rs")
    while read -r file; do
        line ASSUMED "$file: $(grep -c '[^[:space:]]' "$file") lines of assembly"
    done < <(sources "kernel/*.s" "$CORE/*.s")
    [ ! -d third_party/luau ] || line ASSUMED 'the C++ Luau engine: its flaws stay inside one app only if process isolation holds'
    line ASSUMED 'processor, firmware, Rust compiler, Kani and its solver'
    if sources '*Cargo.toml' | xargs grep -qE '^vstd\b'; then
        bad UNKNOWN 'Verus code exists, but this script does not run Verus'
    else
        line NONE 'no proof covers every size: no crate uses Verus'
    fi
    line NONE 'no result from a real phone'
}

mode=${1:-}
case $mode in fast | all | proofs) shift ;; *) usage ;; esac
[ "$mode" = proofs ] || [ "$#" = 0 ] || usage
mkdir -p "$LOGS"
line COMMIT "$(git rev-parse --short=12 HEAD)$([ -z "$(git status --porcelain)" ] || printf '+changes')"
case $mode in
    proofs) proofs "$@" ;;
    fast) tests; simulator; trusted; line 'NOT RUN' 'proofs' ;;
    all) tests; simulator; trusted; proofs ;;
esac
exit "$failed"
