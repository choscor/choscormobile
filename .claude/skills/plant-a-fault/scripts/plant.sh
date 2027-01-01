#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat >&2 <<'EOF'
Usage: plant.sh FILE SED_EXPRESSION EXPECTED_REGEX COMMAND...

Copies the repository, changes FILE in the copy, and runs COMMAND there.
Your working tree is never changed.

  exit 0  CAUGHT   passes without the fault, fails with it, output matches EXPECTED_REGEX
  exit 1  MISSED   the fault went unnoticed
  exit 2  INVALID  the trial shows nothing; the reason is printed
EOF
    exit 2
}

invalid() { printf 'INVALID  %s\n' "$1"; exit 2; }

[ "$#" -ge 4 ] || usage
file=$1 edit=$2 expected=$3
shift 3

root=$(git rev-parse --show-toplevel)
cache=${XDG_CACHE_HOME:-$HOME/.cache}/choscor-plant
copy=$cache/$(printf '%s' "$root" | cksum | cut -d ' ' -f 1)
log=$copy/target/plant.log
mkdir -p "$copy/target"
mkdir "$copy.lock" 2>/dev/null || invalid "another trial is running, or one was killed: remove $copy.lock"
trap 'rmdir "$copy.lock"' EXIT

fresh=$copy.fresh
rm -rf "$fresh"
mkdir -p "$fresh"
(cd "$root" && git ls-files -z --cached --others --exclude-standard |
    while IFS= read -r -d '' path; do
        [ ! -e "$path" ] || printf '%s\0' "$path"
    done | tar --exclude=.git -cf - --null -T -) | tar -xmf - -C "$fresh"
(cd "$copy" && find . \( -path ./target -o -path ./.git \) -prune -o ! -type d -print0) |
    while IFS= read -r -d '' path; do
        [ -e "$fresh/$path" ] || rm "$copy/$path"
    done
(cd "$fresh" && find . ! -type d -print0) |
    while IFS= read -r -d '' path; do
        cmp -s "$fresh/$path" "$copy/$path" && continue
        mkdir -p "$(dirname "$copy/$path")"
        cp -pP "$fresh/$path" "$copy/$path"
    done
rm -rf "$fresh"
[ ! -d "$root/target/proof-tools" ] || ln -sfn "$root/target/proof-tools" "$copy/target/proof-tools"
cd "$copy"
git init -q
git add -A
[ -f "$file" ] || invalid "no such file: $file"

"$@" >"$log" 2>&1 </dev/null || { tail -n 20 "$log"; invalid 'the command already fails without the fault'; }

cp "$file" target/plant.original
sed "$edit" target/plant.original >"$file"
! cmp -s target/plant.original "$file" || invalid 'the edit changed nothing'
diff target/plant.original "$file" || true

status=0
"$@" >"$log" 2>&1 </dev/null || status=$?
if [ "$status" = 0 ]; then
    printf 'MISSED   %s\n' "$*"
    exit 1
fi
printf 'exit status %s\n' "$status" >>"$log"
if grep -qE '^error(\[E[0-9]+\])?: .*(could not compile|aborting due)|^error\[E' "$log"; then
    tail -n 20 "$log"
    invalid 'the changed code does not compile'
fi
grep -E -m 3 -- "$expected" "$log" || { tail -n 20 "$log"; invalid "it failed, but not with: $expected"; }
printf 'CAUGHT   %s\n' "$*"
