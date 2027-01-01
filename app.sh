#!/bin/sh
set -eu

start=$PWD
cd "$(dirname "$0")"

if [ ! -d third_party/luau/VM ]; then
	git submodule update --init --depth 1 third_party/luau
fi

host=$(rustc -vV | sed -n 's/^host: //p')
cargo build --quiet --release --locked --package choscormobile-apphost --target "$host"
program=$PWD/target/$host/release/choscormobile-apphost
cd "$start"
exec "$program" "$@"
