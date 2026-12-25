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
# A fake Steam root (native Steam, account 12345) and the app's package, rebuilt before each program.
fake="$out/fake"
reset_fake() {
  rm -rf "$fake"; mkdir -p "$fake/fakehome/.local/share/Steam/userdata/12345/config" "$fake/pkg"
  for f in capsule header hero logo icon; do printf '%s' "$f" > "$fake/pkg/$f.png"; done
  printf '{"app_id": "io.github.stealthx3.example", "name": "Example", "tags": ["IceSuite"], "art": {"capsule": "capsule.png", "header": "header.png", "hero": "hero.png", "logo": "logo.png", "icon": "icon.png"}}' > "$fake/pkg/steam-shortcut.json"
}
export ISD_ABI_STEAM_OPTIONS="{\"app_id\": \"io.github.stealthx3.example\", \"env\": {}, \"flatpak_info\": \"/nonexistent\", \"home\": \"$fake/fakehome\", \"steam_config\": \"$fake/pkg/steam-shortcut.json\", \"state_dir\": \"$fake/state\"}"
reset_fake
LD_LIBRARY_PATH="$lib" "$out/abi_test" > "$out/cpp.txt"
(cd bindings/kotlin && gradle -q --no-daemon :abi-test:installDist)
# P2: IceBreaker's own tests for the code the library took over, against the binding
(cd bindings/kotlin && ISD_LIB_DIR="$lib" gradle -q --no-daemon test)
echo "gate-abi: IceBreaker's tests pass against the port (bindings/kotlin/src/test)"
reset_fake
JAVA_OPTS="-Djna.library.path=$lib" tests/abi/kotlin/build/install/abi-test/bin/abi-test > "$out/kotlin.txt"
readelf -d "$lib/libicesuite_desktop.so" | grep -q 'SONAME.*libicesuite_desktop.so.1' || { echo "gate-abi: soname is not libicesuite_desktop.so.1"; exit 1; }
cat "$out/cpp.txt"
if diff -u "$out/cpp.txt" "$out/kotlin.txt"; then echo "gate-abi: PASS (C++ and Kotlin print the same $(wc -l < "$out/cpp.txt") lines)"; else echo "gate-abi: FAIL"; exit 1; fi
