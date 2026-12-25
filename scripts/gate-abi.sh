#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# P0 gate: the C++ and the Kotlin test program each call the library and must print the same lines.
set -euo pipefail
cd "$(dirname "$0")/.."
. "$HOME/.cargo/env" 2>/dev/null || true
cargo build --release --locked -p icesuite-desktop-ffi
lib="$PWD/target/release"
ln -sf libicesuite_desktop.so "$lib/libicesuite_desktop.so.1"
out="$PWD/target/abi"; mkdir -p "$out"
g++ -std=c++17 -Wall -Wextra -Werror -Iinclude tests/abi/abi_test.cpp -L"$lib" -licesuite_desktop -o "$out/abi_test"
LD_LIBRARY_PATH="$lib" "$out/abi_test" > "$out/cpp.txt"
(cd bindings/kotlin && gradle -q --no-daemon :abi-test:installDist)
JAVA_OPTS="-Djna.library.path=$lib" tests/abi/kotlin/build/install/abi-test/bin/abi-test > "$out/kotlin.txt"
readelf -d "$lib/libicesuite_desktop.so" | grep -q 'SONAME.*libicesuite_desktop.so.1' || { echo "gate-abi: soname is not libicesuite_desktop.so.1"; exit 1; }
cat "$out/cpp.txt"
if diff -u "$out/cpp.txt" "$out/kotlin.txt"; then echo "gate-abi: PASS (C++ and Kotlin print the same $(wc -l < "$out/cpp.txt") lines)"; else echo "gate-abi: FAIL"; exit 1; fi
