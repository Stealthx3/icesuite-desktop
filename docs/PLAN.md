# icesuite-desktop plan

The working plan for icesuite-desktop 1.0, from the binding development plan (`plan/components/desktop.md`
in the IceSuite planning folder, 28 November 2026; its Decisions are in [DECISIONS.md](DECISIONS.md)). The
owner approved the start on 24 December; work began on 25 December. Each phase ends at a gate; refinement
pass R1 reviews the released library with IceBreaker's dependency set. The progress page is generated from
the checkboxes below.

**Schedule (25 Dec, revised).** The master plan forecasts weeks 6–7 (28 Dec – 10 Jan) with 1.0 around
8 January. That is a forecast, not a deadline: icesuite-desktop goes into the 2.0s if it is ready and doesn't
hold them up (their adoption starts in week 9). Starting on 25 Dec puts the build three days ahead of week 6,
so P0–P3 fit before 8 January. Under the owner's chapter 6, refinement pass R1 runs set by set, once all of
an application's dependency set is released. icesuite-desktop is therefore reviewed with IceBreaker's set
after its own release, not phase by phase on Wednesdays. **The forecast holds if** P0–P3 pass their gates
by about 6 January and the owner signs P4 off. **What would break it:** the real-Steam half of P1's gate
needs a signed-in Steam account in a lab guest, which only the owner can give (a sitting); CI can't run
until the remote (`Stealthx3/icesuite-desktop`) exists; and lab slots are shared under the three-guest cap.
**What brings it back:** the parity half of P1 doesn't wait for the real-Steam check, so P2 and P3 go on.
The real-Steam check joins the owner's next sitting, and P3 can move into week 8 (the plan's slack week)
without delaying any 2.0. The modules are kept apart (one per file, each behind its own C calls) so that
R1 can review and standardize them alongside IceBreaker's other foundations.

## Phase 0 — Scaffold (start of week 6)
- [x] **0.1** Local repository: LGPL-2.1-or-later, README, decision log, changelog, the standards vendored (Repo Structure, PII Redaction v1.1, Token & Usage v1.3, Progress Bar, Post-Mortem, VM Lab v1.4, Steam Shortcut v1), devkit 1.2.0 pinned
- [x] **0.2** The Rust workspace (`icesuite-desktop-core`, `-ffi`, `-cli`) and the C ABI: context, errors, strings, versions, `isd_context_info` (API in [API.md](API.md))
- [x] **0.3** The cbindgen header `include/icesuite_desktop.h`, checked for drift (`scripts/gen-header.sh --check`)
- [x] **0.4** The Kotlin binding (JNA) in `bindings/kotlin`, and a C++ and a Kotlin test program
- [x] **0.5** CI config (`.github/workflows/ci.yml`) for when the remote exists
- [x] **0.6** A lab guest from icesuite-lab's Rust image (base `rust`), with a JDK and the Kotlin compiler
- [x] **0.7** Gate: the C++ and the Kotlin test program each call the library and get the same answer, in a lab guest. Passed in the lab 25 Dec (`docs/gates/P0.md`); reviewed and merged by the coordinating session 25 Dec

## Phase 1 — steam (week 6)
- [x] **1.1** The binary VDF reader and writer, with Python's dict-order semantics
- [x] **1.2** Discovery (native and Flatpak Steam, accounts), the shortcut ID, add, refresh, remove and status, as the helper does them
- [x] **1.3** `icesuite-desktop steam …`: the helper's commands, JSON output and exit codes
- [x] **1.4** The consent rules in the library: the first-run offer once with "Not now" remembered, Steam closed before Add and Remove, art refresh only on request with `art_update` in status, the Flatpak-Steam command shown and never run
- [x] **1.5** The C ABI and Kotlin binding for `steam_status`, `steam_add`, `steam_refresh_art`, `steam_remove`, `steam_decline_offer`
- [x] **1.6** The parity harness: every case in both apps' helper tests, run with the Python helper and the port on the same fake roots
- [x] **1.7** Gate (parity): byte-identical shortcut files, backups and art to the Python helper's on every case. Passed in the lab 25 Dec, 16 cases and 66 steps (`docs/gates/P1.md`); reviewed and merged
- [x] **1.8** Gate (real Steam): a real Steam client shows the shortcut with all five images. Owner-reported pass, native and Flatpak, 30 Dec 2026; machine not recorded, no artefacts in the lab guest (`docs/gates/P1.md`)

## Phase 2 — session, windows, launch (weeks 6–7)
- [x] **2.1** `session`: Game Mode, nested Gamescope, launched by Steam or plain desktop; the full-screen answer (from IceBreaker's `DesktopWindowMode`, `GameSessionEnvironment`)
- [x] **2.2** `windows`: Game Mode window tagging with the app's Steam app ID (from `GameModeWindowTagger`)
- [x] **2.3** `launch`: host launches through `flatpak-spawn --host`, the session's display and Steam Input variables passed on; direct outside a Flatpak (from `HostAppLaunch`, `LinuxLaunch`)
- [x] **2.4** C ABI and Kotlin binding for the three modules
- [x] **2.5** Gate: IceBreaker's tests for that code pass against the port; in a lab guest running nested Gamescope, a launched program's windows are tagged and shown. IceBreaker's tests pass (11/11) and tagging passes on Xvfb with Game Mode's environment; nested Gamescope can't run on the guests' software Vulkan, so the coordinating session accepted the Xvfb run (option c, 25 Dec) and the real check goes to IceBreaker 2.0's beta on the owner's Deck (`docs/gates/P2.md`)

## Phase 3 — sandbox and wording (week 7)
- [x] **3.1** `sandbox`: the permissions in force from `/.flatpak-info`, and each feature's check with the `flatpak override` command that fixes a gap (from `SandboxPermissions`)
- [x] **3.2** The shared message catalog: Add to Steam, quit Steam first, art refresh, a missing permission
- [x] **3.3** C ABI and Kotlin binding
- [x] **3.4** Gate: for each test `/.flatpak-info`, every feature's check names the missing permission and the right `flatpak override` command. Passed in the lab 25 Dec: 7 files, 63 checks (`docs/gates/P3.md`); approved and merged

## Phase 4 — 1.0 (week 7; released as 1.0.0 on 30 Dec 2026)
- [x] **4.1** Documentation: consumer guide for C++, Kotlin and the Flatpak manifest (`docs/CONSUMERS.md`); 1.0 readiness (`docs/RELEASE-1.0.md`)
- [x] **4.2** Steam Shortcut Standard v1.1 drafted, pointing at icesuite-desktop (`docs/standards/drafts/`; sent to the coordinating session; ai-assets is the owner's). The real-Steam sitting (owner-reported pass, 30 Dec) left no lessons to add
- [x] **4.3** Gate: the sample Qt and Compose apps add themselves to Steam through the library in the lab. Passed on a fake Steam 25 Dec, 23/23 (`docs/gates/P4.md`); approved, and the owner accepted the 1.0 gate 30 Dec
- [ ] **4.4** Tag 1.0 and publish through icesuite-release (owner). Tagged `v1.0.0` on c2430e2, 30 Dec; publishing waits for the owner

## 1.1 — released as 1.1.0 on 31 Dec 2026
- [x] **5.1** The IceCaps Kotlin binding for IceBreaker 2.0 (`bindings/kotlin`, package `…icesuite.caps`); 7 tests pass against IceCaps c563e35's three scenarios in the lab (`tests/icecaps/run.sh`); joins main after the 1.0 tag

## Later 1.x
- [ ] **5.2** The Windows backend (WS7); planned for 1.1, moved out when the owner released 1.1.0 with the binding alone

## Open items
- The GitHub repository `Stealthx3/icesuite-desktop`: created 26 Dec, public; CI runs on every push.
- icesuite-release has no reusable workflow for a Rust library (its reusable ones build Flatpaks, images, Jellyfin plug-ins and Windows apps); `ci.yml` is this repository's own until one exists.
- Nested Gamescope in a lab guest needs a GPU-backed Vulkan device: a Fedora base after the second lab host arrives. Meanwhile the Deck check is in IceBreaker 2.0's beta checklist.
- Phase 1c's real-Steam test (icesuite-lab) hasn't run yet, so P1 has no lessons from it to take in; 1.8 (owner-reported pass, 30 Dec) was the first real-Steam check.
