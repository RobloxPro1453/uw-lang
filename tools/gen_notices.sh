#!/usr/bin/env bash
# Writes the two THIRD_PARTY_NOTICES.md anew after a dependency changed. `ci.yml` (job `license`) makes the same lists
# and stops when they differ; its npm part is taken from there, so there is one copy of it.
# Needs cargo-about (the version `ci.yml` names) and node.   tools/gen_notices.sh [folder of the repository]
set -euo pipefail
cd "${1:-$(dirname "$0")/..}"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
list() { cargo about generate about.hbs --config about.toml --manifest-path "$1" --locked --all-features --fail -o "$tmp/raw.md"; tr -d '\r' < "$tmp/raw.md"; }
list Cargo.toml > "$tmp/root.md"
list studio/src-tauri/Cargo.toml > "$tmp/studio.md"
awk '/name: Studio npm license gate/ { on = 1 } on && /^ *NODE$/ { exit } reading { print } on && /<<.NODE.$/ { reading = 1 }' .github/workflows/ci.yml > "$tmp/npm.js"
NOTICES_OUT="$tmp/npm.md" node "$tmp/npm.js"
cp "$tmp/root.md" THIRD_PARTY_NOTICES.md
cat "$tmp/studio.md" "$tmp/npm.md" > studio/THIRD_PARTY_NOTICES.md
