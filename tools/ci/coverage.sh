#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
set -eu
here=$(cd "$(dirname "$0")" && pwd)
if [ "$(basename "${1:-}")" = rustc ]; then
    exec "$@" -C instrument-coverage
fi

report=$1
features="--no-default-features --features harbour-helsinking/window"
target=${CARGO_TARGET_DIR:-$here/../../target}
tools=$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin
profiles=$(mktemp -d)
export LLVM_PROFILE_FILE="$profiles/%p-%4m.profraw"
export RUSTC_WORKSPACE_WRAPPER="$here/coverage.sh"

cargo test --workspace --locked $features
cargo build -p harbour-helsinking --locked $features
python3 "$here/../smoke.py" "$target/debug/harbour-helsinking"

objects=$(cargo test --workspace --locked $features --no-run --message-format=json |
    python3 "$here/test_binaries.py")
"$tools/llvm-profdata" merge -sparse -o "$profiles/all.profdata" "$profiles"/*.profraw
"$tools/llvm-cov" export --format=lcov --instr-profile="$profiles/all.profdata" \
    --ignore-filename-regex='/\.cargo/|/rustc/|/target/' \
    $objects --object="$target/debug/harbour-helsinking" > "$report"
grep -c '^SF:' "$report"
