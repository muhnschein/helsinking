#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
set -eu
sdk=$(cd "$1" && pwd)
mkdir -p "$2"
out=$(cd "$2" && pwd)
root=$(cd "$(dirname "$0")/../.." && pwd)
triple=aarch64-unknown-linux-gnu
gcc="$sdk/bin/aarch64-meego-linux-gnu-gcc"

export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$gcc"
export TARGET_CC="$gcc"
export TARGET_CXX="$sdk/bin/aarch64-meego-linux-gnu-g++"
export TARGET_AR="$sdk/bin/aarch64-meego-linux-gnu-ar"
export QT_INCLUDE_PATH="$sdk/sysroot/usr/include/qt5"
export DEVICE_LIBRARY_PATH="$sdk/linklib"
rust_maps=""
c_maps=""
map() {
    rust_maps="$rust_maps --remap-path-prefix=$1=$2"
    c_maps="$c_maps -ffile-prefix-map=$1=$2"
}
map "$sdk" /sdk
map "${CARGO_HOME:-$HOME/.cargo}" /cargo
export TARGET_CFLAGS="$c_maps"
export TARGET_CXXFLAGS="$c_maps"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-Wl,--as-needed -C link-arg=-Wl,-z,relro,-z,now$rust_maps"
export CARGO_TARGET_DIR="$out/target"
export CARGO_INCREMENTAL=0

cd "$root"
rustup target add "$triple" > /dev/null
cargo build --release --locked --target "$triple" -p harbour-helsinking --no-default-features --features sailfish
cp -f "$CARGO_TARGET_DIR/$triple/release/harbour-helsinking" "$out/harbour-helsinking"
ls -l "$out/harbour-helsinking"
