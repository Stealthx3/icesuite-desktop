// SPDX-License-Identifier: LGPL-2.1-or-later
//! `session`: where the app runs (Game Mode, nested Gamescope, launched by Steam, a plain desktop), the
//! full-screen answer, and the session variables a host launch passes on. Ported from IceBreaker's
//! `DesktopWindowMode` and `GameSessionEnvironment`.

use serde_json::{Value, json};

use crate::context::Context;

/// Where the app runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A plain desktop session.
    Desktop = 0,
    /// SteamOS's Game Mode (`XDG_CURRENT_DESKTOP=gamescope`).
    GameMode = 1,
    /// Gamescope nested on a desktop (`GAMESCOPE_WAYLAND_DISPLAY` set).
    GamescopeNested = 2,
    /// Launched by Steam (`SteamGameId` set) outside Gamescope.
    SteamLaunched = 3,
}

impl Kind {
    /// The name used in results.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Desktop => "desktop",
            Kind::GameMode => "game_mode",
            Kind::GamescopeNested => "gamescope_nested",
            Kind::SteamLaunched => "steam_launched",
        }
    }
}

/// Variables passed on to a game started under Gamescope, so it lands in the same display and Steam session.
pub const FORWARDED: [&str; 8] = [
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "GAMESCOPE_WAYLAND_DISPLAY",
    "SteamGameId",
    "SteamAppId",
    "SteamOverlayGameId",
    "STEAM_GAME_DISPLAY_0",
    "ENABLE_GAMESCOPE_WSI",
];

/// Steam Input's variables, passed on whenever Steam launched the app.
pub const STEAM_INPUT: [&str; 3] = [
    "SteamVirtualGamepadInfo",
    "EnableConfiguratorSupport",
    "SteamDeck",
];

const SDL_CONTROLLER_PREFIX: &str = "SDL_GAMECONTROLLER";

fn raw<'a>(ctx: &'a Context, key: &str) -> Option<&'a str> {
    ctx.env_all().get(key).map(String::as_str)
}

/// Under Gamescope at all (Game Mode or nested): IceBreaker's `isGamescope`.
pub fn is_gamescope(ctx: &Context) -> bool {
    raw(ctx, "XDG_CURRENT_DESKTOP").is_some_and(|v| v.eq_ignore_ascii_case("gamescope"))
        || raw(ctx, "GAMESCOPE_WAYLAND_DISPLAY").is_some_and(|v| !v.trim().is_empty())
}

/// Launched by Steam (`SteamGameId` set and not empty).
pub fn steam_launched(ctx: &Context) -> bool {
    raw(ctx, "SteamGameId").is_some_and(|v| !v.is_empty())
}

/// Where the app runs.
pub fn kind(ctx: &Context) -> Kind {
    if raw(ctx, "XDG_CURRENT_DESKTOP").is_some_and(|v| v.eq_ignore_ascii_case("gamescope")) {
        Kind::GameMode
    } else if is_gamescope(ctx) {
        Kind::GamescopeNested
    } else if steam_launched(ctx) {
        Kind::SteamLaunched
    } else {
        Kind::Desktop
    }
}

/// The Steam app ID the app runs under in Gamescope, as `STEAM_GAME` holds it; `None` outside Gamescope
/// or without one (IceBreaker's `GameModeWindowRules.appId`).
pub fn steam_app_id(ctx: &Context) -> Option<u32> {
    if !is_gamescope(ctx) {
        return None;
    }
    let n: i64 = raw(ctx, "SteamAppId")?.trim().parse().ok()?;
    u32::try_from(n).ok().filter(|&n| n >= 1)
}

/// Whether to open full screen: always under Gamescope (F11 does nothing there); elsewhere the command
/// line's `--fullscreen` / `--windowed` when given, else the app's setting.
pub fn fullscreen(ctx: &Context, setting: bool, override_: Option<bool>) -> bool {
    is_gamescope(ctx) || override_.unwrap_or(setting)
}

/// The full-screen override from the app's command line: `--fullscreen` wins over `--windowed`.
pub fn override_from_args<S: AsRef<str>>(args: &[S]) -> Option<bool> {
    if args.iter().any(|a| a.as_ref() == "--fullscreen") {
        Some(true)
    } else if args.iter().any(|a| a.as_ref() == "--windowed") {
        Some(false)
    } else {
        None
    }
}

/// The `flatpak-spawn --host` options that put a host program in the app's display and Steam session.
/// Under Gamescope: the [`FORWARDED`] variables the app has, plus `--unset-env=WAYLAND_DISPLAY` where it
/// has none. Whenever Steam launched the app: Steam Input's variables and every `SDL_GAMECONTROLLER*`.
pub fn spawn_options(ctx: &Context) -> Vec<String> {
    let mut display = Vec::new();
    if is_gamescope(ctx) {
        for name in FORWARDED {
            if let Some(v) = raw(ctx, name) {
                display.push(format!("--env={name}={v}"));
            }
        }
        if raw(ctx, "WAYLAND_DISPLAY").is_none_or(str::is_empty) {
            display.push("--unset-env=WAYLAND_DISPLAY".into());
        }
    }
    let mut out = display.clone();
    if steam_launched(ctx) {
        let mut names: Vec<&str> = STEAM_INPUT
            .into_iter()
            .filter(|n| raw(ctx, n).is_some())
            .collect();
        let mut sdl: Vec<&str> = ctx
            .env_all()
            .keys()
            .map(String::as_str)
            .filter(|k| k.starts_with(SDL_CONTROLLER_PREFIX))
            .collect();
        sdl.sort_unstable();
        names.extend(sdl);
        for n in names {
            let opt = format!("--env={n}={}", raw(ctx, n).unwrap_or_default());
            if !display.contains(&opt) {
                out.push(opt);
            }
        }
    }
    out
}

/// What the app needs to know about its session, as JSON.
pub fn info(ctx: &Context, setting: bool, override_: Option<bool>) -> Value {
    json!({
        "isd": crate::RESULT_FORMAT,
        "kind": kind(ctx).as_str(),
        "gamescope": is_gamescope(ctx),
        "steam_launched": steam_launched(ctx),
        "steam_app_id": steam_app_id(ctx),
        "fullscreen": fullscreen(ctx, setting, override_),
    })
}

#[cfg(test)]
mod tests {
    //! IceBreaker's `DesktopWindowModeTest` and `GameSessionEnvironmentTest`, case for case.
    use super::*;

    fn ctx(env: &[(&str, &str)]) -> Context {
        let env: serde_json::Map<String, Value> =
            env.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
        Context::from_json(Some(
            &json!({"env": env, "flatpak_info": "/nonexistent"}).to_string(),
        ))
        .unwrap()
    }

    #[test]
    fn the_setting_decides_without_a_flag() {
        let c = ctx(&[]);
        assert!(!fullscreen(&c, false, None));
        assert!(fullscreen(&c, true, None));
    }

    #[test]
    fn a_flag_overrides_the_setting() {
        let c = ctx(&[]);
        assert!(fullscreen(&c, false, Some(true)));
        assert!(!fullscreen(&c, true, Some(false)));
    }

    #[test]
    fn gamescope_is_always_full_screen() {
        assert!(fullscreen(
            &ctx(&[("XDG_CURRENT_DESKTOP", "gamescope")]),
            false,
            Some(false)
        ));
        assert!(is_gamescope(&ctx(&[("XDG_CURRENT_DESKTOP", "gamescope")])));
        assert!(is_gamescope(&ctx(&[(
            "GAMESCOPE_WAYLAND_DISPLAY",
            "gamescope-0"
        )])));
        assert!(!is_gamescope(&ctx(&[("XDG_CURRENT_DESKTOP", "KDE")])));
    }

    #[test]
    fn flags_parse() {
        assert_eq!(override_from_args(&["--fullscreen"]), Some(true));
        assert_eq!(
            override_from_args(&["--windowed", "--size=800x600"]),
            Some(false)
        );
        assert_eq!(override_from_args(&["--key-pipe=/tmp/x"]), None);
    }

    #[test]
    fn outside_game_mode_nothing_is_forwarded() {
        assert!(
            spawn_options(&ctx(&[("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "wayland-0")])).is_empty()
        );
    }

    #[test]
    fn game_mode_forwards_display_and_steam_ids_and_clears_wayland() {
        let c = ctx(&[
            ("DISPLAY", ":1"),
            ("GAMESCOPE_WAYLAND_DISPLAY", "gamescope-0"),
            ("SteamGameId", "18172863204802166784"),
            ("SteamAppId", "4231199437"),
            ("XAUTHORITY", "/run/flatpak/Xauthority"),
        ]);
        assert_eq!(
            spawn_options(&c),
            [
                "--env=DISPLAY=:1",
                "--env=GAMESCOPE_WAYLAND_DISPLAY=gamescope-0",
                "--env=SteamGameId=18172863204802166784",
                "--env=SteamAppId=4231199437",
                "--unset-env=WAYLAND_DISPLAY",
            ]
        );
    }

    #[test]
    fn a_wayland_display_the_app_has_is_kept() {
        let c = ctx(&[
            ("XDG_CURRENT_DESKTOP", "gamescope"),
            ("WAYLAND_DISPLAY", "gamescope-0"),
        ]);
        assert_eq!(spawn_options(&c), ["--env=WAYLAND_DISPLAY=gamescope-0"]);
    }

    #[test]
    fn steam_controller_variables_reach_the_game() {
        let c = ctx(&[
            ("XDG_CURRENT_DESKTOP", "gamescope"),
            ("WAYLAND_DISPLAY", "gamescope-0"),
            ("SteamGameId", "1"),
            ("SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD", "1"),
            ("SDL_GAMECONTROLLER_IGNORE_DEVICES", "0x28de/0x1205"),
            ("SteamVirtualGamepadInfo", "/tmp/gamepad.info"),
            ("SDL_VIDEODRIVER", "x11"),
        ]);
        assert_eq!(
            spawn_options(&c),
            [
                "--env=WAYLAND_DISPLAY=gamescope-0",
                "--env=SteamGameId=1",
                "--env=SteamVirtualGamepadInfo=/tmp/gamepad.info",
                "--env=SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD=1",
                "--env=SDL_GAMECONTROLLER_IGNORE_DEVICES=0x28de/0x1205",
            ]
        );
    }

    #[test]
    fn steam_controller_variables_also_outside_game_mode_but_only_under_steam() {
        let steam = ctx(&[
            ("SteamGameId", "1"),
            ("SDL_GAMECONTROLLER_IGNORE_DEVICES", "0x28de/0x1205"),
        ]);
        assert_eq!(
            spawn_options(&steam),
            ["--env=SDL_GAMECONTROLLER_IGNORE_DEVICES=0x28de/0x1205"]
        );
        assert!(spawn_options(&ctx(&[("SDL_GAMECONTROLLER_IGNORE_DEVICES", "x")])).is_empty());
    }

    #[test]
    fn kinds_and_app_ids() {
        // GameModeWindowRules.appId
        assert_eq!(
            steam_app_id(&ctx(&[
                ("XDG_CURRENT_DESKTOP", "gamescope"),
                ("SteamAppId", " 4231199437 ")
            ])),
            Some(4231199437)
        );
        assert_eq!(steam_app_id(&ctx(&[("SteamAppId", "5")])), None);
        assert_eq!(
            steam_app_id(&ctx(&[
                ("XDG_CURRENT_DESKTOP", "gamescope"),
                ("SteamAppId", "0")
            ])),
            None
        );
        assert_eq!(
            steam_app_id(&ctx(&[
                ("XDG_CURRENT_DESKTOP", "gamescope"),
                ("SteamAppId", "4294967296")
            ])),
            None
        );
        assert_eq!(
            kind(&ctx(&[("XDG_CURRENT_DESKTOP", "gamescope")])),
            Kind::GameMode
        );
        assert_eq!(
            kind(&ctx(&[("GAMESCOPE_WAYLAND_DISPLAY", "gamescope-0")])),
            Kind::GamescopeNested
        );
        assert_eq!(kind(&ctx(&[("SteamGameId", "1")])), Kind::SteamLaunched);
        assert_eq!(
            kind(&ctx(&[("GAMESCOPE_WAYLAND_DISPLAY", "  ")])),
            Kind::Desktop
        );
    }
}
