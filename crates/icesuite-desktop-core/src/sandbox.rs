// SPDX-License-Identifier: LGPL-2.1-or-later
//! `sandbox`: the permissions actually in force, read from `/.flatpak-info` (the manifest merged with the
//! user's and the system's overrides), checked against what a feature needs. For a gap it gives the
//! `flatpak override` command that would close it, for the app to show. It never runs it.
//!
//! Ported from IceBreaker's `FlatpakInfo` and `FlatpakFilesystems`, keeping their rules. The built-in features
//! are the ones every IceSuite app shares. An app describes its own (IceBreaker's emulator folders, a games
//! folder) as a [`Spec`].

use std::collections::BTreeMap;
use std::fs;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::context::{Context, Error};

/// What a feature needs. Every list is optional; a feature with none is always available (a portal).
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// The feature's name in results.
    pub name: String,
    /// Each folder must be reachable. Written as the `--filesystem=` value that grants it (`~/Emulation`,
    /// `~/.steam:rw`, `xdg-config/retroarch`); the part after `:` is the access the fix asks for.
    #[serde(default)]
    pub filesystems: Vec<String>,
    /// Each D-Bus name must be talkable on the session bus (`org.freedesktop.Flatpak`).
    #[serde(default)]
    pub talk_names: Vec<String>,
    /// One of these devices (`all`, `input`); the fix asks for the first.
    #[serde(default)]
    pub devices_any: Vec<String>,
    /// One of these sockets (`wayland`, `x11`); the fix asks for the first.
    #[serde(default)]
    pub sockets_any: Vec<String>,
    /// Each shared resource (`network`, `ipc`).
    #[serde(default)]
    pub shared: Vec<String>,
}

/// Steam's three folders, as the Steam Shortcut Standard grants them.
pub const STEAM_FOLDERS: [&str; 3] = [
    "~/.steam",
    "~/.steam/steam",
    "~/.var/app/com.valvesoftware.Steam",
];

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// The built-in features, shared by every IceSuite app.
pub fn builtin(name: &str) -> Option<Spec> {
    let mut sp = Spec {
        name: name.to_string(),
        ..Default::default()
    };
    match name {
        "steam" => sp.filesystems = STEAM_FOLDERS.iter().map(|f| format!("{f}:rw")).collect(),
        "host_launch" => sp.talk_names = s(&["org.freedesktop.Flatpak"]),
        "controllers" => sp.devices_any = s(&["all", "input"]),
        "network" => sp.shared = s(&["network"]),
        "audio" => sp.sockets_any = s(&["pulseaudio"]),
        "gpu" => sp.devices_any = s(&["dri", "all"]),
        "display" => sp.sockets_any = s(&["wayland", "x11", "fallback-x11"]),
        "notifications" | "screenshots" => {}
        _ => return None,
    }
    Some(sp)
}

/// The built-in features' names, in order.
pub const BUILTIN: [&str; 9] = [
    "steam",
    "host_launch",
    "controllers",
    "network",
    "audio",
    "gpu",
    "display",
    "notifications",
    "screenshots",
];

/// `/.flatpak-info`, parsed: section → key → value (later keys win, as IceBreaker's parser).
#[derive(Debug, Clone, Default)]
pub struct Info {
    sections: BTreeMap<String, BTreeMap<String, String>>,
}

impl Info {
    /// Parses the keyfile as IceBreaker does: trimmed lines, `[section]`, `key=value`, `#` comments.
    pub fn parse(text: &str) -> Self {
        let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut current: Option<String> = None;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') && line.ends_with(']') && line.len() >= 2 {
                let name = line[1..line.len() - 1].to_string();
                sections.entry(name.clone()).or_default();
                current = Some(name);
            } else if let Some((k, v)) = line.split_once('=')
                && !line.starts_with('#')
                && let Some(c) = &current
            {
                sections
                    .entry(c.clone())
                    .or_default()
                    .insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        Self { sections }
    }

    fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections.get(section)?.get(key).map(String::as_str)
    }

    /// A `;`-separated list from `[Context]`.
    pub fn list(&self, key: &str) -> Vec<String> {
        self.get("Context", key)
            .map(|v| {
                v.split(';')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The policy for a name on the session bus (`talk`, `own`, `see`).
    pub fn bus_policy(&self, name: &str) -> Option<&str> {
        self.get("Session Bus Policy", name)
    }

    /// The app ID the file names (`[Application] name`).
    pub fn app_id(&self) -> Option<&str> {
        self.get("Application", "name")
    }
}

/// IceBreaker's `FlatpakFilesystems.covers`: whether the entries reach `folder` (an absolute path).
pub fn covers(entries: &[String], folder: &str, home: &str) -> bool {
    let target = folder.trim_end_matches('/');
    let plain: Vec<&str> = entries
        .iter()
        .map(|e| e.split(':').next().unwrap_or_default())
        .collect();
    let matches = |entry: &str| -> bool {
        if entry == "host" {
            return true;
        }
        if entry == "home" || entry == "~" {
            return target.starts_with(&format!("{home}/"));
        }
        let path = if let Some(rest) = entry.strip_prefix("~/") {
            format!("{home}/{rest}")
        } else if entry.starts_with('/') {
            entry.to_string()
        } else {
            return false;
        };
        let path = path.trim_end_matches('/');
        target == path || target.starts_with(&format!("{path}/"))
    };
    let (denied, allowed): (Vec<&str>, Vec<&str>) = plain.iter().partition(|e| e.starts_with('!'));
    allowed.iter().any(|e| matches(e)) && !denied.iter().any(|e| matches(&e[1..]))
}

/// IceBreaker's `hasFilesystem`: the wanted entry (before `:`) listed as is, or, for `~/` paths, covered.
/// One change: a feature that asks for write access (`:rw`, `:create`) isn't satisfied by a read-only
/// (`:ro`) grant, which IceBreaker counts.
fn has_filesystem(entries: &[String], wanted: &str, home: &str) -> bool {
    let (wanted, mode) = wanted.split_once(':').unwrap_or((wanted, ""));
    let needs_write = matches!(mode, "rw" | "create");
    let writable: Vec<String>;
    let entries = if needs_write {
        writable = entries
            .iter()
            .filter(|e| !e.ends_with(":ro") || e.starts_with('!'))
            .cloned()
            .collect();
        &writable[..]
    } else {
        entries
    };
    if entries.iter().any(|e| e.split(':').next() == Some(wanted)) {
        return true;
    }
    match wanted.strip_prefix("~/") {
        Some(rest) => covers(entries, &format!("{home}/{rest}"), home),
        None => false,
    }
}

/// The result of checking one feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// The feature's name.
    pub name: String,
    /// Whether everything it needs is in force.
    pub granted: bool,
    /// The `flatpak override` arguments that would grant what's missing.
    pub missing: Vec<String>,
}

/// Checks a feature against a parsed `/.flatpak-info`.
pub fn check_info(info: &Info, spec: &Spec, home: &str) -> Check {
    let filesystems = info.list("filesystems");
    let (devices, sockets, shared) = (
        info.list("devices"),
        info.list("sockets"),
        info.list("shared"),
    );
    let mut missing = Vec::new();
    for f in &spec.filesystems {
        if !has_filesystem(&filesystems, f, home) {
            missing.push(format!("--filesystem={f}"));
        }
    }
    for n in &spec.talk_names {
        if info.bus_policy(n) != Some("talk") {
            missing.push(format!("--talk-name={n}"));
        }
    }
    if let Some(first) = spec.devices_any.first()
        && !spec.devices_any.iter().any(|d| devices.contains(d))
    {
        missing.push(format!("--device={first}"));
    }
    if let Some(first) = spec.sockets_any.first()
        && !spec.sockets_any.iter().any(|d| sockets.contains(d))
    {
        missing.push(format!("--socket={first}"));
    }
    for r in &spec.shared {
        if !shared.contains(r) {
            missing.push(format!("--share={r}"));
        }
    }
    Check {
        name: spec.name.clone(),
        granted: missing.is_empty(),
        missing,
    }
}

/// The command that grants `flags` to `app_id`, for the app to show. Never run by the library.
pub fn override_command(flags: &[String], app_id: &str) -> String {
    let mut parts = vec!["flatpak override --user".to_string()];
    parts.extend(flags.iter().cloned());
    parts.push(app_id.to_string());
    parts.join(" ")
}

fn read_info(ctx: &Context) -> Option<Info> {
    fs::read_to_string(ctx.flatpak_info())
        .ok()
        .map(|t| Info::parse(&t))
}

fn home(ctx: &Context) -> String {
    ctx.home()
        .map(|h| h.to_string_lossy().trim_end_matches('/').to_string())
        .unwrap_or_default()
}

/// A feature from the request: a built-in name, or a JSON [`Spec`].
pub fn spec_from(feature: &str) -> Result<Spec, Error> {
    let f = feature.trim();
    if f.starts_with('{') {
        let sp: Spec = serde_json::from_str(f).map_err(|e| Error::new(format!("feature: {e}")))?;
        if sp.name.is_empty() {
            return Err(Error::new("feature: name is empty"));
        }
        Ok(sp)
    } else {
        builtin(f).ok_or_else(|| {
            Error::new(format!(
                "feature: unknown {f:?} (use one of {})",
                BUILTIN.join(", ")
            ))
        })
    }
}

fn check_json(ctx: &Context, info: Option<&Info>, spec: &Spec) -> Value {
    match info {
        None => {
            json!({"feature": spec.name, "sandboxed": false, "granted": true, "missing": [], "command": null})
        }
        Some(i) => {
            let c = check_info(i, spec, &home(ctx));
            let app = ctx.app_id().or(i.app_id()).unwrap_or("APP_ID");
            let command = (!c.granted).then(|| override_command(&c.missing, app));
            json!({"feature": c.name, "sandboxed": true, "granted": c.granted, "missing": c.missing, "command": command})
        }
    }
}

/// One feature's check, as JSON: `feature`, `sandboxed`, `granted`, `missing` (flags) and `command`.
/// Outside a sandbox everything is granted.
pub fn check(ctx: &Context, feature: &str) -> Result<Value, Error> {
    let spec = spec_from(feature)?;
    Ok(check_json(ctx, read_info(ctx).as_ref(), &spec))
}

/// The permissions in force and every built-in feature's check, as JSON.
pub fn permissions(ctx: &Context) -> Value {
    let info = read_info(ctx);
    let features: Vec<Value> = BUILTIN
        .iter()
        .filter_map(|n| builtin(n))
        .map(|sp| check_json(ctx, info.as_ref(), &sp))
        .collect();
    let context = info.as_ref().map(|i| {
        json!({
            "filesystems": i.list("filesystems"),
            "shared": i.list("shared"),
            "sockets": i.list("sockets"),
            "devices": i.list("devices"),
            "talk_names": i.sections.get("Session Bus Policy").map(|m| {
                m.iter().filter(|(_, v)| v.as_str() == "talk").map(|(k, _)| k.clone()).collect::<Vec<_>>()
            }).unwrap_or_default(),
        })
    });
    json!({
        "isd": crate::RESULT_FORMAT,
        "sandboxed": info.is_some(),
        "app_id": ctx.app_id().or(info.as_ref().and_then(Info::app_id)),
        "context": context,
        "features": features,
    })
}

#[cfg(test)]
mod tests;
