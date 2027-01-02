#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

CORE=kcore
HOST_CRATES='kcore lock sms modem sound slots startup store luau ui shell apphost'
LOGS=target/evidence
failed=0

usage() {
    cat >&2 <<'EOF'
Usage: evidence.sh fast | all | design | proofs [HARNESS...]

  fast    tests, simulator and trusted code; proofs are reported as not run
  all     fast, then every proof (minutes)
  design  only the Verus proofs (seconds)
  proofs  every proof, or only the Kani proofs whose name contains HARNESS

Exits with 0 only if nothing is FAILED, VACUOUS or UNKNOWN.
EOF
    exit 2
}

line() { printf '%-9s%s\n' "$1" "$2"; }
bad() { line "$1" "$2"; failed=1; }
sources() { git ls-files --cached --others --exclude-standard -- "$@"; }

pinned() { sed -n "s/^$1=//p" prove.sh 2>/dev/null || true; }

design_proofs() {
    local file version verus name probe=$LOGS/probe.rs log=$LOGS/verus.log
    version=$(pinned VERUS_VERSION)
    verus=target/proof-tools/verus-$version/verus-x86-linux/verus
    if [ -z "$(sources 'proofs/*.rs')" ]; then
        line NONE 'no Verus proof exists'
        return
    fi
    if [ ! -x "$verus" ]; then
        bad UNKNOWN 'Verus proofs not run: run ./prove.sh once to install the pinned tools'
        return
    fi
    while read -r file; do
        if ! "$verus" --no-cheating --triggers-mode silent "$file" >"$log" 2>&1 ||
            ! grep -qE 'results:: [1-9][0-9]* verified, 0 errors' "$log"; then
            bad FAILED "$file, see $log"
            continue
        fi
        awk '/^(pub )?proof fn / { inside = 1 }
             { print }
             inside && /^\{$/ { print "assert(false);"; inside = 0 }' "$file" >"$probe"
        "$verus" --triggers-mode silent --multiple-errors 1 "$probe" >"$log" 2>&1 || true
        while read -r name; do
            if grep -qx "$name" "$LOGS/refuted.txt"; then
                line DESIGN "$file: $name"
            else
                bad VACUOUS "$file: $name (its conditions can never hold, or the probe did not reach it)"
            fi
        done < <(
            awk 'NR == FNR { if ($1 == "-->" && failed) { split($2, at, ":"); bad[at[2]] = 1 }; failed = /^error: assertion failed/; next }
                 /^(pub )?proof fn / { name = $0; sub(/^(pub )?proof fn /, "", name); sub(/[(<].*/, "", name) }
                 FNR in bad && /^assert\(false\);$/ { print name }' "$log" "$probe" >"$LOGS/refuted.txt"
            sed -nE 's/^(pub )?proof fn ([a-z0-9_]+).*/\2/p' "$file"
        )
    done < <(sources 'proofs/*.rs')
}

probe_code() {
    awk 'FNR == 1 { probed = 0; name = "" }
         /^(    )?#\[cfg_attr\(verus_keep_ghost, verus_spec\(/ { probed = 1 }
         /^    };$/ { probed = 0 }
         { print }
         probed && /^(    )?(pub(\(crate\))? )?(const )?fn / { name = $0; sub(/.*fn /, "", name); sub(/[(<].*/, "", name) }
         name != "" && /\{$/ { print "#[cfg(verus_keep_ghost)] proof! { assert(false); } // " name; name = ""; probed = 0 }' "$1"
}

messaging_code() {
    local file name number verus probe=$LOGS/probe log=$LOGS/verus-code.log
    local flags=(--triggers-mode silent --edition 2024 --crate-type lib --crate-name choscormobile_kcore)
    verus=$PWD/target/proof-tools/verus-$(pinned VERUS_VERSION)/verus-x86-linux/verus
    [ -x "$verus" ] || return 0
    if ! "$verus" --no-cheating "${flags[@]}" "$CORE/src/lib.rs" >"$log" 2>&1 ||
        ! grep -qE 'results:: [1-9][0-9]* verified, 0 errors' "$log"; then
        bad FAILED "$CORE/src/system.rs, see $log"
        return
    fi
    rm -rf "$probe"
    mkdir -p "$probe"
    cp -R "$CORE" proofs "$probe"
    while read -r file; do probe_code "$file" >"$probe/$file"; done < <(grep -l 'verus_spec(' "$CORE"/src/*.rs)
    (cd "$probe" && "$verus" "${flags[@]}" --multiple-errors 1 "$CORE/src/lib.rs") >"$log" 2>&1 || true
    grep -A1 '^error: assertion failed' "$log" >"$LOGS/refuted-code.txt" || true
    while IFS=: read -r file number name; do
        if grep -qE -- "--> $file:$number:" "$LOGS/refuted-code.txt"; then
            line PROVED "$file: ${name##*// }"
        else
            bad VACUOUS "$file: ${name##*// } (its conditions can never hold, or the probe did not reach it)"
        fi
    done < <(cd "$probe" && grep -nE 'assert\(false\); } // ' "$CORE"/src/*.rs)
}

code_proofs() {
    local version log=$LOGS/kani.log filters=() name status=0
    if [ -z "$(sources "$CORE/src/*.rs" | xargs grep -l 'kani::proof' 2>/dev/null)" ]; then
        line NONE 'no Kani proof exists'
        return
    fi
    version=$(pinned KANI_VERSION)
    if [[ $(cargo kani --version 2>/dev/null) != *" ${version:-missing} "* ]]; then
        bad UNKNOWN 'Kani proofs not run: run ./prove.sh once to install the pinned tools'
        return
    fi
    for name in "$@"; do filters+=(--harness "$name"); done
    cargo kani --manifest-path "$CORE/Cargo.toml" --output-format terse -j "$(getconf _NPROCESSORS_ONLN)" \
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
    local crate log
    for crate in $HOST_CRATES; do
        log=$LOGS/tests-$crate.log
        if [ ! -f "$crate/Cargo.toml" ]; then
            line NONE "no $crate crate exists"
        elif cargo test --release --locked --manifest-path "$crate/Cargo.toml" --target host-tuple >"$log" 2>&1; then
            sed -n "s|^test \(.*\) \.\.\. ok\$|$crate: \1|p" "$log" | while read -r name; do line TESTED "$name"; done
            ! grep -E '^test .* \.\.\. ignored' "$log" || bad UNKNOWN "$crate has ignored tests"
        else
            bad FAILED "$crate tests, see $log"
        fi
    done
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
    line ASSUMED 'processor, firmware, Rust compiler, Verus, Kani and their solvers'
    line ASSUMED 'the kernel picks the right messaging step for each kernel call, and the process that made it'
    line ASSUMED 'the processor reads page tables as kcore/src/spaces.rs does, and forgets an address before its page is used again'
    line ASSUMED 'nothing but kcore/src/spaces.rs writes into the page tables of a process, and the manifest shares the right pages'
    line NONE 'no result from a real phone'
}

mode=${1:-}
case $mode in fast | all | design | proofs) shift ;; *) usage ;; esac
[ "$mode" = proofs ] || [ "$#" = 0 ] || usage
mkdir -p "$LOGS"
line COMMIT "$(git rev-parse --short=12 HEAD)$([ -z "$(git status --porcelain)" ] || printf '+changes')"
case $mode in
    design) design_proofs; messaging_code ;;
    proofs) [ "$#" != 0 ] || { design_proofs; messaging_code; }; code_proofs "$@" ;;
    fast) tests; simulator; trusted; line 'NOT RUN' 'proofs' ;;
    all) tests; simulator; trusted; design_proofs; messaging_code; code_proofs ;;
esac
exit "$failed"
