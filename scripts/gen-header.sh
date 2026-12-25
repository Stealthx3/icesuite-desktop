#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Regenerates include/icesuite_desktop.h with cbindgen (a build tool, MPL-2.0; not linked).
# `--check` fails when the committed header is out of date.
set -euo pipefail
cd "$(dirname "$0")/.."
. ~/.cargo/env 2>/dev/null || true
command -v cbindgen >/dev/null || cargo install cbindgen --locked --version 0.29.2 >/dev/null
out=include/icesuite_desktop.h
if [ "${1:-}" = --check ]; then
  tmp="$(mktemp)"; trap 'rm -f "$tmp"' EXIT
  cbindgen --quiet --config crates/icesuite-desktop-ffi/cbindgen.toml --crate icesuite-desktop-ffi --output "$tmp" crates/icesuite-desktop-ffi
  diff -u "$out" "$tmp" && echo "header: current"
else
  cbindgen --quiet --config crates/icesuite-desktop-ffi/cbindgen.toml --crate icesuite-desktop-ffi --output "$out" crates/icesuite-desktop-ffi
  echo "header: $out"
fi
