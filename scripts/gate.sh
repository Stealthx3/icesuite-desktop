#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# The quality bar, run in the lab guest: fmt, clippy, tests, header drift, then each phase's gate scripts.
set -euo pipefail
cd "$(dirname "$0")/.."
. "$HOME/.cargo/env" 2>/dev/null || true
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
scripts/gen-header.sh --check
scripts/gate-abi.sh
[ -x tests/parity/run.py ] && python3 -I tests/parity/run.py
[ -x tests/sandbox/run.py ] && python3 -I tests/sandbox/run.py
echo "gate: PASS"
