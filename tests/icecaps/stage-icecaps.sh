#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Runs on the host. Exports IceCaps at the pinned commit (and InputCaps v1.0.0 into build/deps, as IceCaps'
# own scripts/vendor-deps.sh does) with `git archive` only: nothing in those repositories changes. Then copies
# the tree into the lab guest for tests/icecaps/build-libicecaps.sh.
#   tests/icecaps/stage-icecaps.sh [DIR_WITH_CHECKOUTS]   (default: the parent folder)
set -euo pipefail
cd "$(dirname "$0")/../.."
ROOT="${1:-..}"
PIN="$(cut -d' ' -f2 tests/fixtures/icecaps-c563e35/.icecaps-pin)"
INPUTCAPS=34edfa14832a86d47cb247cc63f55cef6f44bd6f     # v1.0.0, as IceCaps' vendor-deps.sh pins it
out="$(mktemp -d)/icecaps-src"; mkdir -p "$out/build/deps/inputcaps-v1.0.0"
git -C "$ROOT/icecaps" archive "$PIN" | tar -x -C "$out"
git -C "$ROOT/inputcaps" archive "$INPUTCAPS" | tar -x -C "$out/build/deps/inputcaps-v1.0.0"
echo "$INPUTCAPS" > "$out/build/deps/inputcaps-v1.0.0/.icecaps-pin"
echo "$PIN" > "$out/.icecaps-commit"
scripts/lab.sh exec 'rm -rf /home/lab/icecaps-src' >/dev/null
scripts/lab.sh put "$out" /home/lab
rm -rf "$(dirname "$out")"
echo "stage: IceCaps $PIN (InputCaps $INPUTCAPS) -> /home/lab/icecaps-src"
