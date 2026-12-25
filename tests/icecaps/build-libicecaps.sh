#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Runs in the lab guest after stage-icecaps.sh: installs what IceCaps' backends link (as its scripts/provision.sh
# lists) and builds libicecaps.so from the staged, pinned source. Prints the library's folder.
set -euo pipefail
src=/home/lab/icecaps-src
[ -f "$src/.icecaps-commit" ] || { echo "build-libicecaps: run tests/icecaps/stage-icecaps.sh on the host first"; exit 1; }
need=()
for p in libasound2-dev libpipewire-0.3-dev libspa-0.2-dev libpulse-dev libjack-jackd2-dev libdbus-1-dev libclang-dev \
         clang libdrm-dev libwayland-dev libxcb1-dev libxcb-randr0-dev libudev-dev pkg-config; do
  dpkg -s "$p" >/dev/null 2>&1 || need+=("$p")
done
[ "${#need[@]}" -eq 0 ] || sudo -E DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends "${need[@]}" >/dev/null
. "$HOME/.cargo/env"
cd "$src"
cargo build --release --locked -q -p icecaps-ffi
lib="$src/target/release"
[ -e "$lib/libicecaps.so.1" ] || ln -sf libicecaps.so "$lib/libicecaps.so.1"
echo "build-libicecaps: IceCaps $(cat .icecaps-commit) -> $lib"
