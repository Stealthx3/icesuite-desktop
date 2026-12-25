#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# P4 gate: the sample Qt and Compose apps add themselves to Steam through the library, in the lab guest.
# Builds both against this checkout, makes their art, then tests/samples/check.py drives them on a fake Steam.
set -euo pipefail
cd "$(dirname "$0")/../.."
. "$HOME/.cargo/env" 2>/dev/null || true
command -v qmake6 >/dev/null || sudo -E DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
  qt6-base-dev cmake >/dev/null
cargo build --release --locked -q -p icesuite-desktop-ffi
lib="$PWD/target/release"; ln -sf libicesuite_desktop.so "$lib/libicesuite_desktop.so.1"
out="$PWD/target/samples"; rm -rf "$out"; mkdir -p "$out"
cmake -S samples/qt -B "$out/qt-build" -DCMAKE_BUILD_TYPE=Release >/dev/null
cmake --build "$out/qt-build" -j4 >/dev/null
(cd samples/compose && gradle -q --no-daemon createDistributable)
python3 -I samples/art/make-art.py "$out/qt-steam" org.example.IceSuiteHelloQt "IceSuite Hello (Qt)" 2a6f97
python3 -I samples/art/make-art.py "$out/compose-steam" org.example.IceSuiteHelloCompose "IceSuite Hello (Compose)" 7f3fbf
python3 -I tests/samples/check.py \
  --qt "$out/qt-build/IceSuiteHelloQt" --qt-steam "$out/qt-steam" \
  --compose "$PWD/samples/compose/build/compose/binaries/main/app/IceSuiteHelloCompose/bin/IceSuiteHelloCompose" \
  --compose-steam "$out/compose-steam" --lib "$lib" --work "$out/work"
