#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

VERUS_VERSION=0.2026.12.27.fb52791
VERUS_SHA256=5ba9497f2f90cf652b3aced4b5cb259cac6345b69f47c4c704c6a8702e78ac75
KANI_VERSION=0.69.0
TOOLS=target/proof-tools
VERUS=$TOOLS/verus-$VERUS_VERSION/verus-x86-linux/verus
LOG=$TOOLS/kani.log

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

[ -x "$VERUS" ] || install_verus
"$VERUS" --no-cheating --triggers-mode silent --edition 2024 --crate-type lib \
    --crate-name choscormobile_kcore kcore/src/lib.rs

[[ "$(cargo +stable kani --version 2>/dev/null)" =~ (^|[[:space:]])"$KANI_VERSION"([[:space:]]|$) ]] || install_kani
cargo +stable kani -p choscormobile-disk -p choscormobile-kcore -p choscormobile-store -p choscormobile-touch --output-format terse -j "$(getconf _NPROCESSORS_ONLN)" | tee "$LOG"
every_cover_is_reached || die 'a proof never reached the case it is about'
echo 'Every proof passed'
