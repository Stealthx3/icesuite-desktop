# Using icesuite-desktop in an app

How an IceSuite app (IceFin Player, IceBreaker, IceTome Reader) takes the library in. The calls themselves
are in [API.md](API.md); this page is about wiring them up: packaging, the two bindings, and the order an app
makes its calls in. The sample apps in [`samples/`](../samples) do all of this in under a hundred lines each.

## What the app ships

| File | Where, in the Flatpak | From |
| --- | --- | --- |
| `libicesuite_desktop.so.1` | `/app/lib/` | `cargo build --release -p icesuite-desktop-ffi` (rename `libicesuite_desktop.so`, or link the soname) |
| `icesuite_desktop.h` | build only | `include/` |
| the Kotlin binding and JNA 5 | the app's jar path | `bindings/kotlin` (JNA: IceBreaker already ships 5.14) |
| `steam-shortcut.json` and the five images | `/app/share/<APP_ID>/steam/` | the app's brand kit (Steam Shortcut Standard §4) |

The library is LGPL-2.1-or-later: ship it as the separate shared library it is, and say so in the app's
licence notices. It doesn't need Python, so the old helper (`/app/bin/<APP_ID>-steam`) and its module go.

### The Flatpak manifest

A sketch, not yet built: each app's 2.0 session proves it in its own manifest.

```yaml
modules:
  - name: icesuite-desktop
    buildsystem: simple
    build-options:
      append-path: /usr/lib/sdk/rust-stable/bin
      env: { CARGO_HOME: /run/build/icesuite-desktop/cargo }
    build-commands:
      - cargo --offline build --release --locked -p icesuite-desktop-ffi
      - install -Dm755 target/release/libicesuite_desktop.so ${FLATPAK_DEST}/lib/libicesuite_desktop.so.1
      - ln -s libicesuite_desktop.so.1 ${FLATPAK_DEST}/lib/libicesuite_desktop.so
      - install -Dm644 include/icesuite_desktop.h ${FLATPAK_DEST}/include/icesuite_desktop.h
    sources:
      - type: git
        url: https://github.com/Stealthx3/icesuite-desktop.git
        tag: v1.0.0
      - cargo-sources.json          # flatpak-cargo-generator.py Cargo.lock
  - name: steam-shortcut
    buildsystem: simple
    build-commands:
      - install -Dm644 -t ${FLATPAK_DEST}/share/${FLATPAK_ID}/steam steam-shortcut.json
          capsule-600x900.png header-920x430.png hero-3840x1240.png logo-1280x720.png icon-256.png
    sources:
      - type: dir
        path: packaging/steam
```

Add `sdk-extensions: [org.freedesktop.Sdk.Extension.rust-stable]`. The `finish-args` don't change from the
Steam Shortcut Standard: Steam's three folders, never `home`. Add `--talk-name=org.freedesktop.Flatpak`
only if the app launches host programs (IceBreaker's emulators).

## The context

Make one context when the app starts and keep it; it's safe to share between threads. Inside the
Flatpak, the defaults find everything (`FLATPAK_ID`, the Steam config under `/app/share`). Pass the app's
display name for the shared wording:

```c
isd_context *ctx = isd_context_new("{\"app_name\": \"IceFin Player\"}");
if (!ctx) log_error(isd_last_error());
```

```kotlin
val desktop = IceSuiteDesktop("""{"app_name": "IceBreaker"}""")   // close() at exit
```

Outside a Flatpak (a native build, the lab) pass `app_id` and `steam_config` yourself. Tests replace the whole
environment with `env`, and point at fake files with `home`, `steam_root` and `flatpak_info`.

## Add to Steam, in the order an app makes the calls

1. **At start:** `isd_steam_status`. If `offer` is true, show the first-run offer once (`steam.offer.*` texts).
   On "Not now", call `isd_steam_decline_offer`; the offer won't come back by itself. If `art_update` is true,
   ask whether to update the artwork (`steam.art_update.*`) and call `isd_steam_refresh_art` only on yes.
2. **In settings:** show the state from `isd_steam_status` (`steam.status.*`), with Add, Update art and
   Remove. If `steam` is false and `steam_access_command` is set, the sandbox can't see Steam's folders: show
   `steam.status.unreachable` with that command. If `flatpak_steam_command` is set, show
   `steam.flatpak_permission` with it before adding.
3. **Add or Remove:** ask the user to quit Steam (`steam.quit_first.*`). On their confirmation call
   `isd_steam_add` / `isd_steam_remove` with `{"steam_closed": true}`. Without it the call writes nothing and
   answers `steam_may_be_running`. Report the result from the number of accounts changed
   (`steam.result.added` / `removed`, with `n`).

The library never draws, never asks, and never changes anything in Steam unless one of these calls asks
it to. Showing the texts and asking the user is the app's job, with its own toolkit.

### C++ (Qt)

```cpp
std::unique_ptr<char, decltype(&isd_string_free)> s(isd_steam_status(ctx), &isd_string_free);
const QJsonObject st = QJsonDocument::fromJson(s.get()).object();
if (st["offer"].toBool()) showFirstRunOffer();
...
std::unique_ptr<char, decltype(&isd_string_free)> r(
    isd_steam_add(ctx, "{\"steam_closed\": true}"), &isd_string_free);
```

### Kotlin (Compose)

```kotlin
val st = JSONObject(desktop.steamStatus())          // org.json, as IceBreaker uses
if (st.getBoolean("offer")) showFirstRunOffer()
val r = JSONObject(desktop.steamAdd(steamClosed = true))
val title = desktop.message("steam.result.added", """{"n": ${r.getJSONArray("results").length()}}""")
```

## Game Mode, Gamescope and host launches

- **Full screen:** `isd_session_fullscreen(ctx, setting, override)`. Pass the app's setting and its
  command-line override (`isd_session_override_from_args`). Under Gamescope it's always full screen.
- **Launching a host program** (IceBreaker's emulators): `isd_launch_start` with `{"argv": [...], "cwd": ...}`
  or `{"flatpak": "org.libretro.RetroArch", "argv": [...]}`. Keep the handle to follow the program
  (`isd_process_wait`) and to stop it (`isd_process_terminate`).
- **Window tagging:** start `isd_windows_tag_start` with each launch and stop it when the launch ends. In
  Game Mode it gives the launched program's windows the app's Steam app ID, so Gamescope shows them; elsewhere
  it does nothing.

## Sandbox self-check

`isd_sandbox_permissions` lists what's in force and checks the built-in features. For the app's own needs,
pass a spec to `isd_sandbox_check`. IceBreaker's emulator folders, for example:

```json
{"name": "emulator_folders", "filesystems": ["~/Emulation", "~/.var/app/org.libretro.RetroArch", "xdg-config/retroarch"]}
```

Show the `command` from a failed check with `sandbox.missing`. Never run it: the user does, in a terminal.

## Moving from the old code

| The app had | It calls instead |
| --- | --- |
| `add_to_steam.py` (both apps) and its module | `isd_steam_*`; the files written are byte-identical, so existing shortcuts are found and kept |
| IceFin Player's silent art refresh at start | `art_update` in the status, then ask (the plan's decision) |
| IceBreaker's `DesktopWindowMode`, `GameSessionEnvironment` | `isd_session_*` |
| IceBreaker's `GameModeWindowTagger` | `isd_windows_tag_*` |
| IceBreaker's `HostShell.spawn`, `HostGameProcess` | `isd_launch_start` and the process handle |
| IceBreaker's `FlatpakInfo`, `SandboxPermissions` | `isd_sandbox_*`, with its folders as specs |

## IceCaps from Kotlin (1.1)

The same Kotlin artifact carries the IceCaps binding (`io.github.stealthx3.icesuite.caps`), so IceBreaker takes
one binding for both libraries. The app ships `libicecaps.so.1` beside `libicesuite_desktop.so.1`.

```kotlin
IceCaps.live().use { caps ->
    caps.probe().use { s ->
        val links = JSONArray(s.linksJson())        // same_device, av_sync, audio_follows_picture, setup
        val pads = s.inputDeviceIds()
        val mode = s.bestMode(s.displayEndpointIds().first(), """{"width": 3840, "height": 2160}""")
    }
}
```

Results are IceCaps' JSON (`icecaps-snapshot-v1`); IceCaps' `docs/consumers.md` describes them. No watches yet:
probe again on the app's own events.
