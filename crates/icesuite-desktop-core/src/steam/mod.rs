// SPDX-License-Identifier: LGPL-2.1-or-later
//! `steam`: the app's non-Steam shortcut and its art (Steam Shortcut Standard v1).
//!
//! Two layers:
//! - [`helper`]: the Python helper (`add_to_steam.py`), port for port. Same discovery, same files written
//!   byte for byte, same JSON and exit codes. `icesuite-desktop steam …` is this layer.
//! - The library calls ([`status`], [`add`], [`refresh_art`], [`remove`], [`decline_offer`]): the helper's
//!   operations under the consent rules, with what an app needs to show (the first-run offer, new art,
//!   the Flatpak-Steam command).

pub mod helper;
pub mod vdf;

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map as JMap, Value as J, json};

use crate::context::{Context, Error, Sandbox};
pub use helper::{Config, Op, Outcome};

/// Steam as a Flatpak.
pub const FLATPAK_STEAM: &str = "com.valvesoftware.Steam";

/// The command Steam-as-Flatpak needs before it can start other Flatpak apps (§7). Shown, never run.
pub const FLATPAK_STEAM_COMMAND: &str =
    "flatpak override --user --talk-name=org.freedesktop.Flatpak com.valvesoftware.Steam";

/// A request to add, refresh or remove.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// One Steam account (its `userdata` number); default every account.
    pub user: Option<String>,
    /// The user has confirmed Steam is closed (needed for add and remove).
    #[serde(default)]
    pub steam_closed: bool,
}

impl Request {
    /// A request from JSON; `None` or blank means the defaults.
    pub fn from_json(text: Option<&str>) -> Result<Self, Error> {
        match text.map(str::trim) {
            None | Some("") => Ok(Self::default()),
            Some(t) => serde_json::from_str(t).map_err(|e| Error::new(format!("request: {e}"))),
        }
    }
}

fn config(ctx: &Context) -> Result<Config, Error> {
    let path = ctx.steam_config().ok_or_else(|| {
        Error::new(
            "steam: no steam_config (pass it in the options, or run in a Flatpak with an app_id)",
        )
    })?;
    Config::load(path).map_err(|e| Error::new(e.message()))
}

/// The Steam installs to look at: the context's one root, or the search under its home.
fn roots(ctx: &Context) -> Vec<(String, bool)> {
    match ctx.steam_root() {
        Some(r) => {
            let r = r.to_string_lossy().into_owned();
            let fp = r.contains(FLATPAK_STEAM);
            vec![(r, fp)]
        }
        None => ctx
            .home()
            .map(|h| helper::steam_roots(&h.to_string_lossy()))
            .unwrap_or_default(),
    }
}

fn state_file(ctx: &Context) -> Option<PathBuf> {
    ctx.state_dir().map(|d| d.join("steam.json"))
}

fn offer_declined(ctx: &Context) -> bool {
    state_file(ctx)
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<J>(&b).ok())
        .and_then(|v| v.get("offer_declined").and_then(J::as_bool))
        .unwrap_or(false)
}

/// Whether the art in Steam's grid differs from the app's for this shortcut ID.
fn art_differs(cfg: &Config, grid: &str, id: u32) -> bool {
    cfg.art.iter().any(|(k, src)| {
        let dst = helper::pjoin(grid, &helper::grid_name(k, id));
        match (fs::read(src), fs::read(dst)) {
            (Ok(a), Ok(b)) => a != b,
            _ => true,
        }
    })
}

/// What the app shows: Steam found, the accounts, whether the app is added, the first-run offer, new art.
/// Reads only.
pub fn status(ctx: &Context) -> Result<J, Error> {
    let cfg = config(ctx)?;
    let mut installs = Vec::new();
    let (mut added, mut art_update, mut any_flatpak) = (false, false, false);
    for (root, fp) in roots(ctx) {
        any_flatpak |= fp;
        let mut accounts = Vec::new();
        let users = helper::steam_users(&root).unwrap_or_default();
        for user in users {
            let a = helper::inspect(&cfg, &root, fp, &user).map_err(|e| Error::new(e.message()))?;
            let upd = a.present && art_differs(&cfg, &a.grid, a.shortcut_id);
            added |= a.present;
            art_update |= upd;
            accounts.push(
                json!({"user": user, "present": a.present, "shortcut_id": a.shortcut_id,
                                 "art_update": upd}),
            );
        }
        installs.push(json!({"root": root, "flatpak": fp, "accounts": accounts}));
    }
    let steam = !installs.is_empty();
    let mut out = JMap::new();
    out.insert("isd".into(), json!(crate::RESULT_FORMAT));
    out.insert("steam".into(), json!(steam));
    out.insert("added".into(), json!(added));
    out.insert(
        "offer".into(),
        json!(steam && !added && !offer_declined(ctx)),
    );
    out.insert("art_update".into(), json!(art_update));
    out.insert("steam_running".into(), json!(helper::steam_running(ctx)));
    out.insert("installs".into(), J::Array(installs));
    out.insert(
        "flatpak_steam_command".into(),
        if any_flatpak {
            json!(FLATPAK_STEAM_COMMAND)
        } else {
            J::Null
        },
    );
    // In a Flatpak without Steam's folders, Steam is invisible rather than absent: give the opt-in (§5).
    let access = (!steam && ctx.sandbox() == Sandbox::Flatpak)
        .then(|| ctx.app_id().map(steam_access_command))
        .flatten();
    out.insert(
        "steam_access_command".into(),
        access.map_or(J::Null, J::String),
    );
    Ok(J::Object(out))
}

/// The opt-in that lets a Flatpak app reach Steam's folders (Steam Shortcut Standard §5). Shown, never run.
pub fn steam_access_command(app_id: &str) -> String {
    format!(
        "flatpak override --user --filesystem=~/.steam:rw --filesystem=~/.steam/steam:rw \
         --filesystem=~/.var/app/{FLATPAK_STEAM}:rw {app_id}"
    )
}

fn run(ctx: &Context, op: Op, req: &Request) -> Result<J, Error> {
    let cfg = config(ctx)?;
    let roots = roots(ctx);
    let mut out = JMap::new();
    out.insert("isd".into(), json!(crate::RESULT_FORMAT));
    out.insert("op".into(), json!(op.as_str()));
    if roots.is_empty() {
        out.insert("outcome".into(), json!(Outcome::NoSteam.as_str()));
        out.insert("results".into(), json!([]));
        return Ok(J::Object(out));
    }
    // The consent rule: Add and Remove only after the user says Steam is closed. Inside the sandbox
    // nothing else can check, so the library never guesses.
    if matches!(op, Op::Add | Op::Remove) && !req.steam_closed {
        out.insert("outcome".into(), json!(Outcome::SteamMayBeRunning.as_str()));
        out.insert("steam_running".into(), json!(helper::steam_running(ctx)));
        out.insert("results".into(), json!([]));
        return Ok(J::Object(out));
    }
    let results = helper::apply_all(
        &cfg,
        &roots,
        req.user.as_deref().filter(|u| !u.is_empty()),
        op,
    )
    .map_err(|e| Error::new(e.message()))?;
    let done = results
        .iter()
        .any(|r| r.get("changed") == Some(&J::Bool(true)));
    let outcome = if done {
        Outcome::Done
    } else {
        Outcome::NothingToDo
    };
    out.insert("outcome".into(), json!(outcome.as_str()));
    out.insert("results".into(), J::Array(results));
    Ok(J::Object(out))
}

/// Adds the shortcut and its art to each account (or `req.user`). Needs `steam_closed`.
pub fn add(ctx: &Context, req: &Request) -> Result<J, Error> {
    run(ctx, Op::Add, req)
}

/// Copies the app's art again for an existing shortcut, touching only the art. Call it after asking.
pub fn refresh_art(ctx: &Context, req: &Request) -> Result<J, Error> {
    run(ctx, Op::Refresh, req)
}

/// Removes the shortcut and its art. Needs `steam_closed`.
pub fn remove(ctx: &Context, req: &Request) -> Result<J, Error> {
    run(ctx, Op::Remove, req)
}

/// Remembers "Not now": the first-run offer won't come back by itself.
pub fn decline_offer(ctx: &Context) -> Result<(), Error> {
    let path = state_file(ctx)
        .ok_or_else(|| Error::new("steam: no state_dir to remember the answer in"))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(|e| Error::new(format!("steam: {}: {e}", dir.display())))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, b"{\"offer_declined\": true}\n")
        .and_then(|()| fs::rename(&tmp, &path))
        .map_err(|e| Error::new(format!("steam: {}: {e}", path.display())))
}

#[cfg(test)]
mod tests;
