#!/bin/sh
# Builds the plugin and packages dist/<id>-<version>.ferroplug (+ .sha256).
set -eu
cd "$(dirname "$0")"
id=$(sed -n 's/^id = "\(.*\)"/\1/p' plugin.toml | head -n1)
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' plugin.toml | head -n1)
cargo build --release --target wasm32-unknown-unknown
target="${CARGO_TARGET_DIR:-target}"
wasm="$target/wasm32-unknown-unknown/release/$(echo "$id" | tr - _).wasm"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp plugin.toml "$stage/plugin.toml"
cp "$wasm" "$stage/plugin.wasm"
cp README.md LICENSE "$stage/"
mkdir -p dist
out="$PWD/dist/$id-$ver.ferroplug"
rm -f "$out"
(cd "$stage" && zip -q -X -9 "$out" plugin.toml plugin.wasm README.md LICENSE)
(cd dist && sha256sum "$id-$ver.ferroplug" > "$id-$ver.ferroplug.sha256")
ls -l dist
cat "dist/$id-$ver.ferroplug.sha256"
