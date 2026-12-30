# icesuite-desktop 1.0 — readiness

Prepared 25 Dec 2026 for the owner's 1.0 gate. **The owner accepted the gate on 30 Dec 2026** ("Accept, tag v1.0.0");
the version is 1.0.0. The tag goes on the merge commit of the version PR. Publishing through icesuite-release
needs its own yes from the owner.

## Gates

| Phase | Gate | State | Evidence |
| --- | --- | --- | --- |
| P0 Scaffold | C++ and Kotlin programs agree, in a lab guest | Passed, merged | `docs/gates/P0.md` |
| P1 steam | Byte-identical to the Python helper on every case | Passed (16 cases, 66 steps), merged | `docs/gates/P1.md` |
| P1 steam | A real Steam client shows the shortcut and its five images | Owner-reported: all checks passed, native and Flatpak, 30 Dec 2026; machine not recorded; no artefacts captured on `lab-icesuite-desktop-steam` | `docs/gates/P1.md`, `tests/real-steam/SITTING.md` |
| P2 session, windows, launch | IceBreaker's tests pass against the port; launched windows tagged | Passed (11/11; tagging on Xvfb, option c), merged | `docs/gates/P2.md` |
| P3 sandbox, wording | Every feature names the missing permission and the right command | Passed (7 files, 63 checks), merged | `docs/gates/P3.md` |
| P4 1.0 | The sample Qt and Compose apps add themselves to Steam in the lab | Passed (23/23, fake Steam) | `docs/gates/P4.md` |

`scripts/gate.sh` runs all of it except the samples (`tests/samples/run.sh`) and the Xvfb tagging test
(`tests/gamescope/tag-test.sh xvfb`). On main it runs fmt, clippy `-D warnings`, 60 unit tests, the header
drift check, the C++ and Kotlin programs, 13 Kotlin tests, parity and the sandbox gate.

## What 1.0 holds

- The C ABI (`libicesuite_desktop.so.1`, ABI 1, 30 functions) with its generated header, and the Kotlin
  (JNA) binding.
- Five modules: `steam`, `session`, `windows`, `launch`, `sandbox`, plus the shared wording (56 English texts).
- `icesuite-desktop`, the command line, including v1's helper commands for scripts.
- Documentation: `docs/API.md`, `docs/CONSUMERS.md`, the Steam Shortcut Standard v1.1 draft.

## What waits on the owner

1. **The real-Steam sitting**: done 30 Dec 2026 by the owner's report (all checks passed, native and Flatpak).
   The machine wasn't recorded and the lab guest holds no artefacts; a re-run on `lab-icesuite-desktop-steam`
   would capture them (shortcuts file, images, screenshots) if the owner wants them.
2. **The GitHub repository** `Stealthx3/icesuite-desktop`: created 26 Dec (sitting-queue row 75); `main` pushed,
   first CI run passed.
3. **The repository's `CLAUDE.md`**: auto mode blocked the session from writing it; the draft is in the
   coordinator's notes.
4. **The Steam Shortcut Standard v1.1** in ai-assets, from `docs/standards/drafts/`. The sitting left no lessons to fold in.
5. **The 1.0 gate**: accepted 30 Dec 2026. Still waiting: **the tag** `v1.0.0` on the version PR's merge commit, and publishing through icesuite-release (the release itself:
   a source tarball and a built `.so` with the header; no reusable library workflow exists yet).
6. **Refinement pass R1** with IceBreaker's dependency set, after the release (owner's chapter 6).

## Known limits in 1.0

- Nested Gamescope wasn't run in the lab (software Vulkan); the Game Mode check is in IceBreaker 2.0's beta on
  the owner's Deck.
- Linux only; Windows is 1.1 (WS7).
- The Flatpak module in `docs/CONSUMERS.md` is a sketch until an app's 2.0 builds it.
- The wording is English only.
