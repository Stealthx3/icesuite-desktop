// SPDX-License-Identifier: LGPL-2.1-or-later
//! The Python helper (`add_to_steam.py`, Steam Shortcut Standard v1), ported line for line.
//!
//! Paths are kept as the helper's strings (`os.path.join`, no normalising), since the shortcut's `icon`
//! field holds one and must match byte for byte. Where the helper would stop with a Python traceback, these
//! functions return [`HelperError::Crash`]; the command exits 1 with nothing on stdout, as Python does.

use std::fs;
use std::path::Path;

use serde_json::{Map as JMap, Value as J, json};

use super::FLATPAK_STEAM;
use super::vdf::{self, Map, Value};
use crate::context::{Context, Sandbox};

/// The helper's `VERSION`, the Steam Shortcut Standard's major version.
pub const VERSION: &str = "1";

/// Config key → Steam grid file name, in the helper's order.
pub const ART: [(&str, &str); 5] = [
    ("capsule", "{id}p.png"),
    ("header", "{id}.png"),
    ("hero", "{id}_hero.png"),
    ("logo", "{id}_logo.png"),
    ("icon", "{id}_icon.png"),
];

/// An operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Add the shortcut, or update it (art and fields).
    Add,
    /// Copy the art again, where the shortcut exists.
    Refresh,
    /// Remove the shortcut and its art.
    Remove,
    /// Report whether the shortcut exists.
    Status,
}

impl Op {
    /// The helper's name for it.
    pub fn as_str(self) -> &'static str {
        match self {
            Op::Add => "add",
            Op::Refresh => "refresh",
            Op::Remove => "remove",
            Op::Status => "status",
        }
    }

    /// From the helper's name.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "add" => Op::Add,
            "refresh" => Op::Refresh,
            "remove" => Op::Remove,
            "status" => Op::Status,
            _ => return None,
        })
    }
}

/// How an add, refresh or remove ended, for the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Something was written.
    Done,
    /// Nothing needed writing (no shortcut to refresh or remove).
    NothingToDo,
    /// No Steam install found.
    NoSteam,
    /// Steam may be running and the user hasn't confirmed it's closed: nothing written.
    SteamMayBeRunning,
}

impl Outcome {
    /// The name used in results.
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Done => "done",
            Outcome::NothingToDo => "nothing_to_do",
            Outcome::NoSteam => "no_steam",
            Outcome::SteamMayBeRunning => "steam_may_be_running",
        }
    }
}

/// Why the helper stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelperError {
    /// The config couldn't be read or parsed (`print('config: …'); return 2`).
    Config(String),
    /// The config is incomplete (`raise SystemExit('config: …')`: exit 1, message on stderr).
    ConfigExit(String),
    /// Anything that would be a Python traceback: exit 1, nothing on stdout.
    Crash(String),
}

impl HelperError {
    /// The message.
    pub fn message(&self) -> String {
        match self {
            HelperError::Config(m) | HelperError::ConfigExit(m) | HelperError::Crash(m) => {
                m.clone()
            }
        }
    }
}

fn crash(e: impl std::fmt::Display) -> HelperError {
    HelperError::Crash(e.to_string())
}

/// `os.path.join(a, b)` for two parts.
pub fn pjoin(a: &str, b: &str) -> String {
    if b.starts_with('/') {
        b.to_string()
    } else if a.is_empty() || a.ends_with('/') {
        format!("{a}{b}")
    } else {
        format!("{a}/{b}")
    }
}

fn pjoin_all(parts: &[&str]) -> String {
    parts
        .iter()
        .skip(1)
        .fold(parts[0].to_string(), |acc, p| pjoin(&acc, p))
}

/// The grid file name for an art key and a shortcut ID.
pub fn grid_name(key: &str, id: u32) -> String {
    let pat = ART
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("{id}", |(_, p)| p);
    pat.replace("{id}", &id.to_string())
}

/// The config (`steam-shortcut.json`), as the helper reads it.
#[derive(Debug, Clone)]
pub struct Config {
    /// `app_id`.
    pub app_id: String,
    /// `name`.
    pub name: String,
    /// `launch_args` (default empty).
    pub launch_args: String,
    /// `tags`: strings or integers, as JSON gives them.
    pub tags: Vec<Value>,
    /// Art key → source path, in the config's order.
    pub art: Vec<(String, String)>,
}

fn py_truthy(v: &J) -> bool {
    match v {
        J::Null => false,
        J::Bool(b) => *b,
        J::Number(n) => n.as_f64() != Some(0.0),
        J::String(s) => !s.is_empty(),
        J::Array(a) => !a.is_empty(),
        J::Object(o) => !o.is_empty(),
    }
}

/// `os.path.abspath(os.path.dirname(...))`'s parent folder of the config, as a string.
fn abs_dir(path: &Path) -> String {
    let p = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|c| c.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    // normpath: drop "." and resolve ".." lexically, as Python's abspath does.
    let mut parts: Vec<String> = Vec::new();
    for c in p.components() {
        use std::path::Component::*;
        match c {
            RootDir | Prefix(_) => parts.clear(),
            CurDir => {}
            ParentDir => {
                parts.pop();
            }
            Normal(s) => parts.push(s.to_string_lossy().into_owned()),
        }
    }
    parts.pop(); // the file itself
    format!("/{}", parts.join("/"))
}

/// Python's `str.strip()` whitespace.
fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

impl Config {
    /// `load_cfg`, with the helper's checks in its order.
    pub fn load(path: &Path) -> Result<Self, HelperError> {
        let text = fs::read(path).map_err(|e| HelperError::Config(format!("config: {e}")))?;
        let cfg: J = serde_json::from_slice(&text)
            .map_err(|e| HelperError::Config(format!("config: {e}")))?;
        let obj = cfg
            .as_object()
            .ok_or_else(|| crash("'list' object has no attribute 'get'"))?;
        for k in ["app_id", "name"] {
            if !obj.get(k).is_some_and(py_truthy) {
                return Err(HelperError::ConfigExit(format!("config: missing \"{k}\"")));
            }
        }
        let base = abs_dir(path);
        let mut art = Vec::new();
        if let Some(a) = obj.get("art") {
            let a = a
                .as_object()
                .ok_or_else(|| crash("'art' is not an object"))?;
            for (k, v) in a {
                let v = v
                    .as_str()
                    .ok_or_else(|| crash("art paths must be strings"))?;
                art.push((k.clone(), pjoin(&base, v)));
            }
        }
        for (k, p) in &art {
            if !ART.iter().any(|(a, _)| a == k) {
                let keys: Vec<&str> = ART.iter().map(|(a, _)| *a).collect();
                return Err(HelperError::ConfigExit(format!(
                    "config: unknown art key \"{k}\" (use {})",
                    keys.join(", ")
                )));
            }
            if !Path::new(p).is_file() {
                return Err(HelperError::ConfigExit(format!(
                    "config: art file missing: {p}"
                )));
            }
        }
        let s = |k: &str| -> Result<String, HelperError> {
            obj.get(k)
                .and_then(J::as_str)
                .map(str::to_string)
                .ok_or_else(|| crash(format!("{k} must be a string")))
        };
        let launch_args = match obj.get("launch_args") {
            None => String::new(),
            Some(J::String(s)) => s.clone(),
            Some(_) => return Err(crash("launch_args must be a string")),
        };
        let mut tags = Vec::new();
        if let Some(t) = obj.get("tags") {
            for x in t.as_array().ok_or_else(|| crash("tags must be a list"))? {
                tags.push(match x {
                    J::String(s) => Value::Str(s.clone()),
                    J::Bool(b) => Value::Int((*b).into()),
                    J::Number(n) if n.is_i64() || n.is_u64() => Value::Int(
                        n.as_i64()
                            .map_or_else(|| n.as_u64().unwrap_or(0).into(), i128::from),
                    ),
                    _ => return Err(crash("tags must be strings or integers")),
                });
            }
        }
        Ok(Self {
            app_id: s("app_id")?,
            name: s("name")?,
            launch_args,
            tags,
            art,
        })
    }
}

/// `steam_roots(home)`: the four places, merged through symlinks, with whether each is Flatpak Steam.
pub fn steam_roots(home: &str) -> Vec<(String, bool)> {
    let cands = [
        pjoin_all(&[home, ".steam", "steam"]),
        pjoin_all(&[home, ".local", "share", "Steam"]),
        pjoin_all(&[
            home,
            ".var",
            "app",
            FLATPAK_STEAM,
            ".local",
            "share",
            "Steam",
        ]),
        pjoin_all(&[home, ".var", "app", FLATPAK_STEAM, "data", "Steam"]),
    ];
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for c in cands {
        if Path::new(&pjoin(&c, "userdata")).is_dir() {
            let r = fs::canonicalize(&c).unwrap_or_else(|_| c.clone().into());
            if !seen.contains(&r) {
                seen.push(r);
                let fp = c.contains(FLATPAK_STEAM);
                out.push((c, fp));
            }
        }
    }
    out
}

/// `steam_users(root)`: numeric folders in `userdata`, except `0`, sorted as strings.
pub fn steam_users(root: &str) -> Result<Vec<String>, HelperError> {
    let ud = pjoin(root, "userdata");
    let mut out: Vec<String> = fs::read_dir(&ud)
        .map_err(|e| crash(format!("{ud}: {e}")))?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|u| {
            !u.is_empty()
                && u.chars().all(|c| c.is_ascii_digit())
                && u != "0"
                && Path::new(&pjoin(&ud, u)).is_dir()
        })
        .collect();
    out.sort();
    Ok(out)
}

/// `steam_running(home)`: `None` inside a sandbox (host processes are invisible), else whether a Steam pid
/// file names a live process.
pub fn steam_running(ctx: &Context) -> Option<bool> {
    if ctx.sandbox() == Sandbox::Flatpak {
        return None;
    }
    let home = ctx
        .home()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    for pidfile in [
        pjoin_all(&[&home, ".steam", "steam.pid"]),
        pjoin_all(&[&home, ".var", "app", FLATPAK_STEAM, ".steam", "steam.pid"]),
    ] {
        if let Some(pid) = fs::read_to_string(pidfile)
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
            && Path::new(&format!("/proc/{pid}")).exists()
        {
            return Some(true);
        }
    }
    Some(false)
}

/// `shortcut_id(exe, name)`: Steam's non-Steam shortcut ID, `crc32(exe + name) | 0x80000000`.
pub fn shortcut_id(exe: &str, name: &str) -> u32 {
    crc32(format!("{exe}{name}").as_bytes()) | 0x8000_0000
}

/// CRC-32 (IEEE 802.3), as zlib's.
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// `launch_fields(cfg, flatpak_steam)`: `Exe`, `StartDir`, `LaunchOptions`.
pub fn launch_fields(cfg: &Config, flatpak_steam: bool) -> (String, String, String) {
    let args = cfg.launch_args.trim_matches(py_space);
    let (exe, opts) = if flatpak_steam {
        (
            "\"/usr/bin/flatpak-spawn\"",
            format!("--host flatpak run {} {args}", cfg.app_id),
        )
    } else {
        ("\"/usr/bin/flatpak\"", format!("run {} {args}", cfg.app_id))
    };
    (
        exe.to_string(),
        "\"/usr/bin/\"".to_string(),
        opts.trim_matches(py_space).to_string(),
    )
}

/// `x & 0xffffffff` for a VDF value Python would accept (an int); anything else is a TypeError.
fn mask(v: &Value) -> Result<u32, HelperError> {
    match v {
        Value::Int(n) => Ok((*n & 0xffff_ffff) as u32),
        other => Err(crash(format!(
            "unsupported operand type(s) for &: '{}' and 'int'",
            other.type_name()
        ))),
    }
}

/// `find_entry(shortcuts, cfg, sid)`: the key of our entry, by `FlatpakAppID` or by ID, keys without case.
fn find_entry(shortcuts: &Map, cfg: &Config, sid: u32) -> Result<Option<String>, HelperError> {
    for (k, e) in &shortcuts.0 {
        let e = e.as_map().ok_or_else(|| {
            crash(format!(
                "'{}' object has no attribute 'items'",
                e.type_name()
            ))
        })?;
        let mut low = Map::new();
        for (kk, vv) in &e.0 {
            low.set(&kk.to_lowercase(), vv.clone());
        }
        if low.get("flatpakappid") == Some(&Value::Str(cfg.app_id.clone())) {
            return Ok(Some(k.clone()));
        }
        let appid = low.get("appid").cloned().unwrap_or(Value::Int(0));
        if mask(&appid)? == sid {
            return Ok(Some(k.clone()));
        }
    }
    Ok(None)
}

fn write_atomic(path: &str, data: &[u8]) -> Result<(), HelperError> {
    let tmp = format!("{path}.tmp");
    fs::write(&tmp, data).map_err(|e| crash(format!("{tmp}: {e}")))?;
    fs::rename(&tmp, path).map_err(|e| crash(format!("{path}: {e}")))
}

fn backup(path: &str, raw: &[u8]) -> Result<(), HelperError> {
    if !raw.is_empty() {
        write_atomic(&format!("{path}.icesuite-backup"), raw)?;
    }
    Ok(())
}

/// `shutil.copyfile`: the bytes only, through any link at the destination.
fn copyfile(src: &str, dst: &str) -> Result<(), HelperError> {
    let data = fs::read(src).map_err(|e| crash(format!("{src}: {e}")))?;
    fs::write(dst, data).map_err(|e| crash(format!("{dst}: {e}")))
}

fn makedirs(p: &str) -> Result<(), HelperError> {
    fs::create_dir_all(p).map_err(|e| crash(format!("{p}: {e}")))
}

fn copy_art(cfg: &Config, grid: &str, sid: u32) -> Result<(), HelperError> {
    for (k, src) in &cfg.art {
        copyfile(src, &pjoin(grid, &grid_name(k, sid)))?;
    }
    Ok(())
}

/// One account's state, without writing (for the library's status).
pub struct Account {
    /// Whether our shortcut is there.
    pub present: bool,
    /// The shortcut's ID: the entry's own if present, else the computed one.
    pub shortcut_id: u32,
    /// The account's grid folder.
    pub grid: String,
}

/// Reads one account without creating anything (unlike the helper's `status`, which makes `config/`).
pub fn inspect(
    cfg: &Config,
    root: &str,
    flatpak_steam: bool,
    user: &str,
) -> Result<Account, HelperError> {
    let cfgdir = pjoin_all(&[root, "userdata", user, "config"]);
    let raw = fs::read(pjoin(&cfgdir, "shortcuts.vdf")).unwrap_or_default();
    let data = vdf::load(&raw).map_err(crash)?;
    let (exe, _, _) = launch_fields(cfg, flatpak_steam);
    let mut sid = shortcut_id(&exe, &cfg.name);
    let empty = Map::new();
    let shortcuts = match data.get("shortcuts") {
        Some(v) => v.as_map().ok_or_else(|| crash("shortcuts is not a map"))?,
        None => &empty,
    };
    let key = find_entry(shortcuts, cfg, sid)?;
    if let Some(k) = &key
        && let Some(id) = shortcuts
            .get(k)
            .and_then(Value::as_map)
            .and_then(|e| e.get("appid"))
    {
        sid = mask(id)?;
    }
    Ok(Account {
        present: key.is_some(),
        shortcut_id: sid,
        grid: pjoin(&cfgdir, "grid"),
    })
}

/// `apply(op, cfg, root, flatpak_steam, user)`: one account. Returns the helper's result object.
pub fn apply(
    op: Op,
    cfg: &Config,
    root: &str,
    flatpak_steam: bool,
    user: &str,
) -> Result<JMap<String, J>, HelperError> {
    let cfgdir = pjoin_all(&[root, "userdata", user, "config"]);
    makedirs(&cfgdir)?;
    let vdf_path = pjoin(&cfgdir, "shortcuts.vdf");
    let raw = if Path::new(&vdf_path).exists() {
        fs::read(&vdf_path).map_err(|e| crash(format!("{vdf_path}: {e}")))?
    } else {
        Vec::new()
    };
    let mut data = vdf::load(&raw).map_err(crash)?;
    data.setdefault("shortcuts", Value::Map(Map::new()));
    let (exe, start, opts) = launch_fields(cfg, flatpak_steam);
    let mut sid = shortcut_id(&exe, &cfg.name);
    let key = {
        let shortcuts = data
            .get("shortcuts")
            .and_then(Value::as_map)
            .ok_or_else(|| crash("'str' object has no attribute 'items'"))?;
        find_entry(shortcuts, cfg, sid)?
    };
    let grid = pjoin(&cfgdir, "grid");
    let entry_id = |data: &Map, k: &str, dflt: u32| -> Result<u32, HelperError> {
        let e = data
            .get("shortcuts")
            .and_then(Value::as_map)
            .and_then(|s| s.get(k))
            .and_then(Value::as_map);
        match e.and_then(|e| e.get("appid")) {
            Some(v) => mask(v),
            None => Ok(dflt),
        }
    };
    let mut r = JMap::new();
    r.insert("user".into(), json!(user));

    match op {
        Op::Status => {
            r.insert("present".into(), json!(key.is_some()));
            r.insert("shortcut_id".into(), json!(sid));
            return Ok(r);
        }
        Op::Refresh => {
            let Some(k) = key else {
                r.insert("changed".into(), json!(false));
                r.insert("reason".into(), json!("no shortcut"));
                return Ok(r);
            };
            sid = entry_id(&data, &k, sid)?;
            makedirs(&grid)?;
            copy_art(cfg, &grid, sid)?;
            r.insert("changed".into(), json!(true));
            r.insert("shortcut_id".into(), json!(sid));
            r.insert("art_only".into(), json!(true));
            return Ok(r);
        }
        Op::Remove => {
            let Some(k) = key else {
                r.insert("changed".into(), json!(false));
                return Ok(r);
            };
            let oid = entry_id(&data, &k, sid)?;
            let shortcuts = data
                .get_mut("shortcuts")
                .and_then(Value::as_map_mut)
                .expect("checked above");
            shortcuts.remove(&k);
            let renumbered = Map(shortcuts
                .0
                .drain(..)
                .enumerate()
                .map(|(i, (_, v))| (i.to_string(), v))
                .collect());
            data.set("shortcuts", Value::Map(renumbered));
            // the helper writes the backup before it serialises (so a failed dump still leaves one)
            backup(&vdf_path, &raw)?;
            write_atomic(&vdf_path, &vdf::dump(&data).map_err(crash)?)?;
            for (_, pat) in ART {
                let p = pjoin(&grid, &pat.replace("{id}", &oid.to_string()));
                if Path::new(&p).exists() {
                    fs::remove_file(&p).map_err(|e| crash(format!("{p}: {e}")))?;
                }
            }
            r.insert("changed".into(), json!(true));
            r.insert("removed".into(), json!(oid));
            return Ok(r);
        }
        Op::Add => {}
    }

    // add, or update: copy art, then write the entry (existing entries keep the user's tags and play time)
    makedirs(&grid)?;
    if let Some(k) = &key {
        sid = entry_id(&data, k, sid)?;
    }
    copy_art(cfg, &grid, sid)?;
    let icon = if cfg.art.iter().any(|(k, _)| k == "icon") {
        pjoin(&grid, &grid_name("icon", sid))
    } else {
        String::new()
    };
    let fields: [(&str, Value); 8] = [
        ("appid", Value::Int(sid.into())),
        ("AppName", Value::Str(cfg.name.clone())),
        ("Exe", Value::Str(exe)),
        ("StartDir", Value::Str(start)),
        ("icon", Value::Str(icon)),
        ("ShortcutPath", Value::Str(String::new())),
        ("LaunchOptions", Value::Str(opts)),
        ("FlatpakAppID", Value::Str(cfg.app_id.clone())),
    ];
    let shortcuts = data
        .get_mut("shortcuts")
        .and_then(Value::as_map_mut)
        .expect("checked above");
    let mut entry = match &key {
        Some(k) => shortcuts
            .get(k)
            .and_then(Value::as_map)
            .cloned()
            .unwrap_or_default(),
        None => Map::new(),
    };
    let lower: Vec<String> = fields.iter().map(|(f, _)| f.to_lowercase()).collect();
    // older Steam wrote some keys in lower case; never leave two spellings
    entry.0.retain(|(k, _)| {
        !(lower.contains(&k.to_lowercase()) && !fields.iter().any(|(f, _)| f == k))
    });
    for (f, v) in fields {
        entry.set(f, v);
    }
    for (k, v) in [
        ("IsHidden", Value::Int(0)),
        ("AllowDesktopConfig", Value::Int(1)),
        ("AllowOverlay", Value::Int(1)),
        ("OpenVR", Value::Int(0)),
        ("Devkit", Value::Int(0)),
        ("DevkitGameID", Value::Str(String::new())),
        ("DevkitOverrideAppID", Value::Int(0)),
        ("LastPlayTime", Value::Int(0)),
    ] {
        entry.setdefault(k, v);
    }
    {
        let tags = entry.setdefault("tags", Value::Map(Map::new()));
        let tags = match tags {
            Value::Map(m) => m,
            other => {
                return Err(crash(format!(
                    "'{}' object has no attribute 'values'",
                    other.type_name()
                )));
            }
        };
        for t in &cfg.tags {
            if !tags.values().any(|v| v == t) {
                let n = tags.len().to_string();
                tags.set(&n, t.clone());
            }
        }
    }
    match &key {
        Some(k) => shortcuts.set(k, Value::Map(entry)),
        None => {
            let n = shortcuts.len().to_string();
            shortcuts.set(&n, Value::Map(entry));
        }
    }
    backup(&vdf_path, &raw)?;
    write_atomic(&vdf_path, &vdf::dump(&data).map_err(crash)?)?;
    r.insert("changed".into(), json!(true));
    r.insert("shortcut_id".into(), json!(sid));
    r.insert("added".into(), json!(key.is_none()));
    Ok(r)
}

/// The helper's loop: every root, every account (or `user`), each result with `steam` and `flatpak_steam`.
pub fn apply_all(
    cfg: &Config,
    roots: &[(String, bool)],
    user: Option<&str>,
    op: Op,
) -> Result<Vec<J>, HelperError> {
    let mut results = Vec::new();
    for (root, fp) in roots {
        let users = match user {
            Some(u) => vec![u.to_string()],
            None => steam_users(root)?,
        };
        for u in users {
            let mut r = apply(op, cfg, root, *fp, &u)?;
            r.insert("steam".into(), json!(root));
            r.insert("flatpak_steam".into(), json!(fp));
            results.push(J::Object(r));
        }
    }
    Ok(results)
}

/// What the helper's `main` prints and returns, from parsed arguments.
pub struct Run {
    /// stdout, including the final newline (empty when the helper would crash).
    pub stdout: String,
    /// stderr.
    pub stderr: String,
    /// The exit code.
    pub code: u8,
}

/// The helper's `main` after argument parsing.
pub fn main(
    ctx: &Context,
    op: Op,
    config: &str,
    user: Option<&str>,
    steam_root: Option<&str>,
    yes: bool,
) -> Run {
    let out = |stdout: String, code: u8| Run {
        stdout,
        stderr: String::new(),
        code,
    };
    let cfg = match Config::load(Path::new(config)) {
        Ok(c) => c,
        Err(HelperError::Config(m)) => {
            return Run {
                stdout: String::new(),
                stderr: format!("{m}\n"),
                code: 2,
            };
        }
        Err(e) => {
            return Run {
                stdout: String::new(),
                stderr: format!("{}\n", e.message()),
                code: 1,
            };
        }
    };
    let home = ctx
        .home()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    let roots = match steam_root.filter(|r| !r.is_empty()) {
        Some(r) => vec![(r.to_string(), r.contains(FLATPAK_STEAM))],
        None => steam_roots(&home),
    };
    if roots.is_empty() {
        return out(
            format!("{}\n", crate::pyjson::dumps(&json!({"steam": false}), None)),
            1,
        );
    }
    if matches!(op, Op::Add | Op::Remove) && !yes {
        let running = steam_running(ctx);
        if running != Some(false) {
            let v = json!({"steam_running": running, "need": "close Steam, then rerun with --yes"});
            return out(format!("{}\n", crate::pyjson::dumps(&v, None)), 3);
        }
    }
    let results = match apply_all(&cfg, &roots, user.filter(|u| !u.is_empty()), op) {
        Ok(r) => r,
        Err(e) => {
            return Run {
                stdout: String::new(),
                stderr: format!("Traceback: {}\n", e.message()),
                code: 1,
            };
        }
    };
    let ok = op == Op::Status
        || results.iter().any(|r| {
            r.get("changed") == Some(&J::Bool(true)) || r.get("present") == Some(&J::Bool(true))
        });
    let v = json!({"version": VERSION, "op": op.as_str(), "results": results});
    out(
        format!("{}\n", crate::pyjson::dumps(&v, Some(1))),
        if ok { 0 } else { 1 },
    )
}
