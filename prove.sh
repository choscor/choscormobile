#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

VERUS_VERSION=0.2026.12.27.fb52791
VERUS_SHA256=5ba9497f2f90cf652b3aced4b5cb259cac6345b69f47c4c704c6a8702e78ac75
KANI_VERSION=0.69.0
TOOLS=target/proof-tools
VERUS=$TOOLS/verus-$VERUS_VERSION/verus-x86-linux/verus
LOG=$TOOLS/kani.log
PROVED_BY_KANI=(kcore disk internet netcard slots sms sound store touch)
SHARE=${1:-0}
SHARES=${2:-1}

die() { printf 'error: %s\n' "$*" >&2; exit 1; }

install_verus() {
    local archive=$TOOLS/verus.zip
    [ "$(uname -sm)" = 'Linux x86_64' ] || die 'the proofs run on 64-bit Intel or AMD Linux only'
    mkdir -p "$TOOLS"
    curl --proto '=https' -fsSL -o "$archive" \
        "https://github.com/verus-lang/verus/releases/download/release/$VERUS_VERSION/verus-$VERUS_VERSION-x86-linux.zip"
    echo "$VERUS_SHA256  $archive" | sha256sum --check --quiet || die 'the Verus download is not the expected file'
    unzip -q -o "$archive" -d "$TOOLS/verus-$VERUS_VERSION"
}

install_kani() {
    cargo +stable install --locked --force kani-verifier --version "$KANI_VERSION"
    cargo +stable kani setup
}

every_cover_is_reached() {
    awk '/cover properties satisfied/ {
            for (i = 2; i < NF; i++)
                if ($i == "of") { seen++; if ($(i - 1) != $(i + 1)) missed = 1 }
        }
        END { exit missed || !seen }' "$LOG"
}

prove_with_verus() {
    [ -x "$VERUS" ] || install_verus
    "$VERUS" --no-cheating --triggers-mode silent --edition 2024 --crate-type lib \
        --crate-name choscormobile_kcore kcore/src/lib.rs
    "$VERUS" --no-cheating --triggers-mode silent --edition 2024 proofs/turns.rs
}

list_kani_proofs() {
    local part
    for part in "${PROVED_BY_KANI[@]}"; do
        (cd "$part" && cargo +stable kani list --format json --output "$LISTS/$part") >&2 || return 1
        jq -er '."standard-harnesses"[][]' "$LISTS/$part/kani-list.json" || return 1
    done
}

prove_with_kani() {
    local proofs chosen=() packages=() name
    [[ "$(cargo +stable kani --version 2>/dev/null)" =~ (^|[[:space:]])"$KANI_VERSION"([[:space:]]|$) ]] || install_kani
    proofs=$(list_kani_proofs)
    [ -z "$(sort <<<"$proofs" | uniq -d)" ] || die 'two proofs have the same name'
    while read -r name; do
        chosen+=(--harness "$name")
    done < <(LC_ALL=C sort <<<"$proofs" | awk -v share="$SHARE" -v shares="$SHARES" 'NR % shares == share')
    [ "${#chosen[@]}" -gt 0 ] || die 'this share has no proofs'
    for name in "${PROVED_BY_KANI[@]}"; do packages+=(-p "choscormobile-$name"); done
    cargo +stable kani "${packages[@]}" --exact "${chosen[@]}" \
        --output-format terse -j "$(getconf _NPROCESSORS_ONLN)" | tee "$LOG"
    grep -qF "Complete - $((${#chosen[@]} / 2)) successfully verified harnesses, 0 failures" "$LOG" ||
        die 'not every proof in this share ran'
    every_cover_is_reached || die 'a proof never reached the case it is about'
}

[[ "$SHARE $SHARES" =~ ^[0-9]+\ [1-9][0-9]*$ ]] && [ "$SHARE" -lt "$SHARES" ] || die 'usage: ./prove.sh [share shares], counting shares from 0'
mkdir -p "$TOOLS"
LISTS=$(mktemp -d)
trap 'rm -rf "$LISTS"' EXIT
[ "$SHARE" != 0 ] || prove_with_verus
prove_with_kani
echo 'Every proof passed'
