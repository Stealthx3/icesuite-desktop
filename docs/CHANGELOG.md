# Changelog

All notable changes to icesuite-desktop. The format follows Keep a Changelog; versions follow SemVer.

## [1.1.0] - 2026-12-31

The IceCaps Kotlin binding. ABI 1 and its 30 functions are unchanged. Release notes: `docs/RELEASE-1.1.md`.

### Added
- The IceCaps Kotlin binding (`io.github.stealthx3.icesuite.caps`: `IceCaps.live()` / `fixture(dir)`, `IceCapsSnapshot`), tested against IceCaps c563e35's deck, desk and living-room fixtures.

## [1.0.0] - 2026-12-30

The first release. ABI 1 (`libicesuite_desktop.so.1`, 30 functions), frozen from here on. The owner accepted the
1.0 gate on 30 Dec 2026.

### Added
- The repository, its plan, decision log and vendored standards.
- The Rust workspace and C ABI: contexts, errors, strings, versions, `isd_context_info`; the generated header `include/icesuite_desktop.h`; the Kotlin (JNA) binding; C++ and Kotlin test programs; CI config.
- `steam`: the Python helper ported (binary VDF, discovery, add, refresh, remove, status), byte-identical on 16 parity cases; `icesuite-desktop steam` with the helper's command line; the consent rules in the library; `isd_steam_status`, `isd_steam_add`, `isd_steam_refresh_art`, `isd_steam_remove`, `isd_steam_decline_offer` and their Kotlin methods.
- `session` (kind, full screen, spawn options), `windows` (Game Mode window tagging, on x11rb), `launch` (host launches through `flatpak-spawn --host`, with a process handle), their C calls and Kotlin methods; `icesuite-desktop session`, `windows-tag` and `launch`.
- `sandbox` (the permissions in force and each feature's check, with the `flatpak override` command to show) and the shared wording (56 messages); `isd_sandbox_permissions`, `isd_sandbox_check`, `isd_message`, the `app_name` and `locale` options; Kotlin methods; `icesuite-desktop sandbox` and `message`.
- `docs/CONSUMERS.md`, the sample Qt and Compose apps (`samples/`), the Steam Shortcut Standard v1.1 draft, `docs/RELEASE-1.0.md`.
