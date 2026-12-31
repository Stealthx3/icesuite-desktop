# icesuite-desktop 1.1.0 — release notes

31 Dec 2026. The owner approved releasing 1.1.0 on 31 Dec 2026. The tag `v1.1.0` goes on the merge commit of the
version PR. Publishing through icesuite-release needs its own yes from the owner, as with 1.0.0.

## What's new

**The IceCaps Kotlin binding** (#3), for IceBreaker 2.0. The Kotlin artifact that carries icesuite-desktop's
binding now also carries `io.github.stealthx3.icesuite.caps`, so an app takes one binding for both libraries:

- `IceCaps.live()` probes the machine. `IceCaps.fixture(dir)` loads a recorded scenario, for tests.
- `IceCapsSnapshot` exposes IceCaps' `icecaps-snapshot-v1` JSON (links, endpoints, best display mode, input
  devices) through typed wrappers, and frees the native snapshot on `close()`.
- It loads IceCaps' own `libicecaps.so.1` through JNA. The app ships it beside `libicesuite_desktop.so.1`.
  Usage is in `docs/CONSUMERS.md` ("IceCaps from Kotlin").

## Compatibility

- The C ABI is unchanged: ABI 1, `libicesuite_desktop.so.1`, 30 functions, and the same header. Apps built
  against 1.0.0 need no change.
- The Kotlin API only grows: the `…icesuite.desktop` package is unchanged.
- The binding is tested against IceCaps c563e35 (`tests/fixtures/icecaps-c563e35/`, pinned by
  `.icecaps-pin`). Later IceCaps releases that keep `icecaps-snapshot-v1` should work, but only c563e35 is tested.

## Verification

- Lab gate (`scripts/gate.sh` in `lab-icesuite-desktop-main`): fmt, clippy, unit tests, the header check, the
  C++ and Kotlin programs, Kotlin tests, parity (16 cases) and the sandbox gate (7 files).
- `tests/icecaps/run.sh`: 7 binding tests against IceCaps c563e35's deck, desk and living-room scenarios. A
  swapped expected file is caught.
- PII scan clean on the tree and the history.

## Not in 1.1.0

- The Windows backend (PLAN 5.2, WS7) was planned for 1.1. It moves to a later 1.x release.
- No IceCaps watches: apps probe again on their own events.
