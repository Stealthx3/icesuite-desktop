#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# The IceCaps binding's tests, in the lab guest: builds libicecaps (build-libicecaps.sh) and runs the Kotlin tests
# against the vendored fixtures.
set -euo pipefail
cd "$(dirname "$0")/../.."
bash tests/icecaps/build-libicecaps.sh
. "$HOME/.cargo/env"
cargo build --release --locked -q -p icesuite-desktop-ffi
export ISD_LIB_DIR="$PWD/target/release" ICECAPS_LIB_DIR=/home/lab/icecaps-src/target/release
export ICECAPS_FIXTURES="$PWD/tests/fixtures/icecaps-c563e35"
(cd bindings/kotlin && gradle -q --no-daemon test --tests 'io.github.stealthx3.icesuite.caps.*')
n="$(grep -h -o 'tests="[0-9]*"' bindings/kotlin/build/test-results/test/TEST-io.github.stealthx3.icesuite.caps.*.xml | grep -o '[0-9]*')"
s="$(grep -h -o 'skipped="[0-9]*"' bindings/kotlin/build/test-results/test/TEST-io.github.stealthx3.icesuite.caps.*.xml | grep -o '[0-9]*')"
[ "$s" = 0 ] || { echo "icecaps binding: $s tests skipped (no fixtures or library?)"; exit 1; }
echo "icecaps binding: PASS ($n tests against IceCaps $(cut -d' ' -f1 tests/fixtures/icecaps-c563e35/.icecaps-pin))"
