# icesuite-desktop C API

The contract every binding follows. The header `include/icesuite_desktop.h` is generated from
`crates/icesuite-desktop-ffi` by cbindgen and is the authority on signatures; this page explains the rules
and the data. Status: **P3**: every 1.0 module is built (context, errors, info, steam, session, windows, launch, sandbox,
wording). Shapes may still change before 1.0. The ABI is frozen at 1.0.

## Rules

- **Library:** `libicesuite_desktop.so.1` (soname carries the ABI major), `ISD_ABI_VERSION` and
  `isd_abi_version()`; `isd_version()` gives the release (`"1.0.0"`).
- **Prefix:** every symbol is `isd_…`, every constant `ISD_…`.
- **Handles are opaque:** `isd_context` (one per app), and later `isd_window_tag`. A context is immutable
  after creation and may be shared between threads; calls on it don't lock each other out.
- **Data in and out is JSON** (UTF-8, objects only) where it has structure; plain integers where the answer
  is one value. Unknown request fields are rejected, so typos fail loudly. Every result object carries
  `"isd": 1`, the result format's version, which grows only by adding fields.
- **Strings:** `char *` results belong to the caller: free them with `isd_string_free`. `const char *`
  results are borrowed: from static storage (`isd_version`) or valid until the next call on the same
  thread (`isd_last_error`).
- **Errors:** a call that fails returns `NULL` (or a negative integer) and sets a thread-local message,
  read with `isd_last_error()`. A call that *works* but can't do what was asked (no Steam, Steam may be
  running) succeeds and says why in its result: that is information for the app to show, not an error.
- **No interface.** Nothing here draws, asks or decides for the user. Texts for the user come from the
  message catalog (P3) by key.
- **Never without the app asking.** No call writes to Steam, starts a program or changes a permission
  unless it is that call's whole purpose; `isd_steam_status` and `isd_sandbox_*` only read.

## The context

```c
isd_context *isd_context_new(const char *options_json);   /* NULL options: all defaults */
void         isd_context_free(isd_context *ctx);
char        *isd_context_info(const isd_context *ctx);      /* JSON, below */
```

Options (every field optional):

| Field | Default | Meaning |
| --- | --- | --- |
| `app_id` | `$FLATPAK_ID` | The app's ID (`io.github.stealthx3.icebreaker-client`) |
| `steam_config` | `/app/share/<app_id>/steam/steam-shortcut.json` inside a Flatpak | The Steam Shortcut Standard config: name, launch arguments, tags, the five images |
| `state_dir` | `$XDG_STATE_HOME/icesuite-desktop/<app_id>` (`~/.local/state` when unset) | Where "Not now" for the first-run offer is remembered |
| `env` | the process environment, read once | Replaces the environment the context sees (tests) |
| `home` | `$HOME` from `env` | The home folder Steam is searched in |
| `steam_root` | `$ICESUITE_DESKTOP_STEAM_ROOT`, else searched | One Steam install instead of searching (tests) |
| `flatpak_info` | `$ICESUITE_DESKTOP_FLATPAK_INFO`, else `/.flatpak-info` | The sandbox description file (tests) |
| `app_name` | none | The app's name as users see it, for the wording's `{app}` |
| `locale` | from `LC_ALL`, `LC_MESSAGES`, `LANG` | The wording's language |

The context reads its environment once, at creation, so its answers don't change under the app and are
the same on every thread. Create a new context to see a changed environment.

`isd_context_info` (the P0 gate's answer; both test programs print it):

```json
{"isd": 1, "version": "1.0.0", "abi": 1, "app_id": "io.github.stealthx3.example",
 "sandbox": "none", "modules": ["steam", "session", "windows", "launch", "sandbox"]}
```

`sandbox` is `"flatpak"` when the sandbox file exists or `FLATPAK_ID` is set, else `"none"`.

## Modules

### steam (P1, built)

```c
char *isd_steam_status(const isd_context *ctx);
char *isd_steam_add(const isd_context *ctx, const char *request_json);
char *isd_steam_refresh_art(const isd_context *ctx, const char *request_json);
char *isd_steam_remove(const isd_context *ctx, const char *request_json);
int   isd_steam_decline_offer(const isd_context *ctx);          /* "Not now"; 0 or -1 */
```

Request: `{"user": "12345", "steam_closed": true}`; `user` defaults to every account. Add and Remove
return `outcome: "steam_may_be_running"` and change nothing unless `steam_closed` is true: the app asks
the user to quit Steam first and passes their answer. Refresh never needs it and touches only the art.

Status:

```json
{"isd": 1, "steam": true, "added": false, "offer": true, "art_update": false, "steam_running": false,
 "installs": [{"root": "…", "flatpak": false,
               "accounts": [{"user": "12345", "present": false, "shortcut_id": 2876543210, "art_update": false}]}],
 "flatpak_steam_command": null, "steam_access_command": null}
```

- `offer`: make the first-run offer now (Steam found, the app in no account, "Not now" not recorded).
- `art_update`: the app's images differ from those in Steam for a shortcut the user added; the app asks,
  then calls `isd_steam_refresh_art`.
- `steam_running`: what a Steam pid file says outside a sandbox; `null` inside one, where host processes
  are invisible. Informational only: Add and Remove still need the user's confirmation.
- `steam_access_command`: inside a Flatpak with no Steam visible, the `flatpak override` that grants
  Steam's three folders (Steam Shortcut Standard §5), for the app to show.
- `flatpak_steam_command`: when Steam is a Flatpak, the one-line `flatpak override` it needs to start
  other Flatpak apps, for the app to show. The library never runs it.
- Results of add, refresh and remove list each account changed, with the helper's fields (`changed`,
  `added`, `removed`, `shortcut_id`) and an `outcome`: `done`, `nothing_to_do`, `no_steam`,
  `steam_may_be_running`.

The files written are byte-identical to the Python helper's (`add_to_steam.py`, Steam Shortcut Standard
v1 §7). `icesuite-desktop steam add|refresh|remove|status --config … [--user ID] [--steam-root DIR] [--yes]`
is the helper's command line, output and exit codes, for the parity tests and for scripts.

### session (P2, built)

```c
int   isd_session_kind(const isd_context *ctx);                 /* ISD_SESSION_DESKTOP, _GAME_MODE, _GAMESCOPE_NESTED, _STEAM_LAUNCHED */
int   isd_session_fullscreen(const isd_context *ctx, int app_setting, int override_);  /* 1 or 0; override ISD_UNSET, 0 or 1 */
int   isd_session_override_from_args(const char *const *argv, size_t argc);           /* --fullscreen 1, --windowed 0, else ISD_UNSET */
char *isd_session_info(const isd_context *ctx, int app_setting, int override_);       /* JSON */
char *isd_session_spawn_options(const isd_context *ctx);       /* {"options": ["--env=…", …]} */
```

- **Game Mode:** `XDG_CURRENT_DESKTOP=gamescope`. **Nested Gamescope:** `GAMESCOPE_WAYLAND_DISPLAY` set (not
  blank). **Launched by Steam:** `SteamGameId` set, outside Gamescope. Otherwise a plain desktop.
- **Full screen:** always under Gamescope (F11 does nothing there); elsewhere the override, else the setting.
- **Spawn options:** under Gamescope, the display and Steam IDs the app has (`DISPLAY`, `WAYLAND_DISPLAY`,
  `GAMESCOPE_WAYLAND_DISPLAY`, `SteamGameId`, `SteamAppId`, `SteamOverlayGameId`, `STEAM_GAME_DISPLAY_0`,
  `ENABLE_GAMESCOPE_WSI`), and `--unset-env=WAYLAND_DISPLAY` where it has none. Whenever Steam launched the
  app: Steam Input's variables and every `SDL_GAMECONTROLLER*`. IceBreaker's behaviour, exactly.

### windows (P2, built)

```c
isd_window_tag *isd_windows_tag_start(const isd_context *ctx, const char *request_json);  /* NULL request: defaults */
int             isd_windows_tag_active(const isd_window_tag *tag);
uint32_t        isd_windows_tag_count(const isd_window_tag *tag);
void            isd_windows_tag_stop(isd_window_tag *tag);       /* stops and frees */
```

Under Gamescope with a Steam app ID (`SteamAppId`, or `{"steam_app_id": n}`), a thread checks the X
display every 250 ms. Each new top-level window without a `STEAM_GAME` gets the app's ID; windows open
when tagging started are left alone. Outside Gamescope the tagger is inactive and does nothing. Start
it with a launch, and stop it when the launch ends.

### launch (P2, built)

```c
char        *isd_launch_plan(const isd_context *ctx, const char *request_json);   /* the command, not run */
isd_process *isd_launch_start(const isd_context *ctx, const char *request_json);
int64_t      isd_process_pid(const isd_process *p);
int          isd_process_wait(const isd_process *p, uint32_t timeout_ms, int32_t *exit_code);  /* 1 exited, 0 running */
int          isd_process_terminate(const isd_process *p);        /* SIGTERM */
void         isd_process_free(isd_process *p);                   /* the program keeps running; reaped on exit */
```

Request: `{"argv": ["retroarch", "-L", "core.so", "game.gb"], "cwd": "/roms", "flatpak": "org.libretro.RetroArch",
"log": "/path/in/sandbox.log"}`. `flatpak` puts `flatpak run <id>` in front of `argv`. Inside a Flatpak the
command becomes `flatpak-spawn --host [--directory=cwd] <spawn options> …`; outside one it runs directly in
`cwd`. Output is discarded unless `log` is given. The exit status is the code, or 128 + the signal.

### sandbox (P3, built)

```c
char *isd_sandbox_permissions(const isd_context *ctx);                  /* JSON */
char *isd_sandbox_check(const isd_context *ctx, const char *feature);   /* JSON */
```

`/.flatpak-info` holds the permissions in force: the manifest merged with the user's and the system's
overrides. `feature` is a built-in name or the app's own spec:

| Built-in | Needs | Fix |
| --- | --- | --- |
| `steam` | `~/.steam`, `~/.steam/steam`, `~/.var/app/com.valvesoftware.Steam`, writable | `--filesystem=…:rw` per missing folder |
| `host_launch` | `org.freedesktop.Flatpak` at `talk` | `--talk-name=org.freedesktop.Flatpak` |
| `controllers` | device `all` or `input` | `--device=all` |
| `network` | shared `network` | `--share=network` |
| `audio` | socket `pulseaudio` | `--socket=pulseaudio` |
| `gpu` | device `dri` or `all` | `--device=dri` |
| `display` | socket `wayland`, `x11` or `fallback-x11` | `--socket=wayland` |
| `notifications`, `screenshots` | nothing (portals) | — |

A spec: `{"name": "emulator_folders", "filesystems": ["~/Emulation", "xdg-config/retroarch"], "talk_names": [],
"devices_any": [], "sockets_any": [], "shared": []}`. A folder counts when it's listed as written, or, for `~/`
paths, when `host`, `home` or a parent covers it and no `!` entry takes it back (IceBreaker's rules). A folder
asked for `:rw` or `:create` isn't covered by a `:ro` grant. A check answers `{"feature", "sandboxed",
"granted", "missing": [flags], "command"}`. `command` is the whole `flatpak override --user … <app_id>`, for the
app to show; the library never runs it. Outside a sandbox everything is granted.

### wording (P3, built)

```c
char *isd_message(const isd_context *ctx, const char *key, const char *args_json);   /* plain text */
```

The shared texts for Add to Steam, the quit-Steam-first ask, new art, the Flatpak-Steam permission, and
the sandbox screen (`crates/icesuite-desktop-core/messages/en.json`). Arguments: `{"app", "n", "command",
"feature"}`; `app` defaults to the context's `app_name` option, and `n` picks the singular or the plural. The
language comes from the context's `locale` option, else `LC_ALL`, `LC_MESSAGES`, `LANG`. Missing languages
and keys fall back to English.

## Bindings

- **C and C++:** the header; IceFin Player links `libicesuite_desktop.so.1` and parses results with
  `QJsonDocument`.
- **Kotlin (JVM):** `bindings/kotlin`, a JNA interface and a small `IceSuiteDesktop` class that owns the
  context and frees every string. IceBreaker's desktop build already ships JNA 5.
