#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
set -eu
here=$(cd "$(dirname "$0")" && pwd)
"$here/apt-install.sh" --no-install-recommends libwayland-dev libxkbcommon-dev libegl-dev libegl1 libgl1-mesa-dri pkg-config python3-coverage python3-pil weston
rustup toolchain install
