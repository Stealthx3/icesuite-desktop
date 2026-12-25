// SPDX-License-Identifier: LGPL-2.1-or-later
//! The context: the app's identity, its options and the environment it saw when it was made.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json};

/// The environment variable that points the library at one Steam install (tests).
pub const ENV_STEAM_ROOT: &str = "ICESUITE_DESKTOP_STEAM_ROOT";
/// The environment variable that replaces `/.flatpak-info` (tests).
pub const ENV_FLATPAK_INFO: &str = "ICESUITE_DESKTOP_FLATPAK_INFO";
/// Flatpak's description of the sandbox an app runs in.
pub const FLATPAK_INFO: &str = "/.flatpak-info";

/// An error the app should see as a failed call (bad options, unreadable config).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl Error {
    /// An error with this message.
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

/// Options for [`Context::new`]. Every field is optional; see `docs/API.md`.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    /// The app's ID; default `$FLATPAK_ID`.
    pub app_id: Option<String>,
    /// The Steam Shortcut Standard config; default `/app/share/<app_id>/steam/steam-shortcut.json` in a Flatpak.
    pub steam_config: Option<PathBuf>,
    /// Where the library remembers the user's answers (the first-run offer).
    pub state_dir: Option<PathBuf>,
    /// The whole environment the context sees, instead of the process's.
    pub env: Option<BTreeMap<String, String>>,
    /// The home folder; default `$HOME` from the environment.
    pub home: Option<PathBuf>,
    /// One Steam install to use instead of searching; default `$ICESUITE_DESKTOP_STEAM_ROOT`.
    pub steam_root: Option<PathBuf>,
    /// The sandbox description file; default `$ICESUITE_DESKTOP_FLATPAK_INFO`, else `/.flatpak-info`.
    pub flatpak_info: Option<PathBuf>,
    /// The app's name as users see it (`IceBreaker`), for the shared wording's `{app}`.
    pub app_name: Option<String>,
    /// The wording's locale (`de_DE.UTF-8`); default from `LC_ALL`, `LC_MESSAGES`, `LANG`.
    pub locale: Option<String>,
}

impl Options {
    /// Options from JSON; `None` or blank text means the defaults.
    pub fn from_json(text: Option<&str>) -> Result<Self, Error> {
        match text.map(str::trim) {
            None | Some("") => Ok(Self::default()),
            Some(t) => serde_json::from_str(t).map_err(|e| Error::new(format!("options: {e}"))),
        }
    }
}

/// Whether the app runs in a sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sandbox {
    /// No sandbox: a native build, the lab.
    None,
    /// A Flatpak sandbox.
    Flatpak,
}

impl Sandbox {
    /// The name used in results.
    pub fn as_str(self) -> &'static str {
        match self {
            Sandbox::None => "none",
            Sandbox::Flatpak => "flatpak",
        }
    }
}

/// An app's context. Immutable after creation, so it can be shared between threads.
#[derive(Debug, Clone)]
pub struct Context {
    app_id: Option<String>,
    env: BTreeMap<String, String>,
    home: Option<PathBuf>,
    steam_root: Option<PathBuf>,
    flatpak_info: PathBuf,
    steam_config: Option<PathBuf>,
    state_dir: Option<PathBuf>,
    sandbox: Sandbox,
    app_name: Option<String>,
    locale: Option<String>,
}

impl Context {
    /// A context from options, reading the process environment unless the options replace it.
    pub fn new(opts: Options) -> Result<Self, Error> {
        let env = match opts.env {
            Some(e) => e,
            None => std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
                .collect(),
        };
        let get = |k: &str| env.get(k).filter(|v| !v.is_empty()).cloned();
        let app_id = opts.app_id.or_else(|| get("FLATPAK_ID"));
        if let Some(id) = &app_id
            && !valid_app_id(id)
        {
            return Err(Error::new(format!(
                "options: app_id {id:?} is not an application ID"
            )));
        }
        let home = opts.home.or_else(|| get("HOME").map(PathBuf::from));
        let steam_root = opts
            .steam_root
            .or_else(|| get(ENV_STEAM_ROOT).map(PathBuf::from));
        let flatpak_info = opts
            .flatpak_info
            .or_else(|| get(ENV_FLATPAK_INFO).map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from(FLATPAK_INFO));
        let sandbox = if get("FLATPAK_ID").is_some() || flatpak_info.exists() {
            Sandbox::Flatpak
        } else {
            Sandbox::None
        };
        let steam_config = opts.steam_config.or_else(|| match (&app_id, sandbox) {
            (Some(id), Sandbox::Flatpak) => Some(PathBuf::from(format!(
                "/app/share/{id}/steam/steam-shortcut.json"
            ))),
            _ => None,
        });
        let state_dir = opts.state_dir.or_else(|| {
            let base = get("XDG_STATE_HOME")
                .map(PathBuf::from)
                .or_else(|| home.as_ref().map(|h| h.join(".local/state")))?;
            Some(
                base.join("icesuite-desktop")
                    .join(app_id.as_deref().unwrap_or("default")),
            )
        });
        Ok(Self {
            app_id,
            env,
            home,
            steam_root,
            flatpak_info,
            steam_config,
            state_dir,
            sandbox,
            app_name: opts.app_name,
            locale: opts.locale,
        })
    }

    /// A context from JSON options (`None`: the defaults).
    pub fn from_json(options: Option<&str>) -> Result<Self, Error> {
        Self::new(Options::from_json(options)?)
    }

    /// The app's ID, when known.
    pub fn app_id(&self) -> Option<&str> {
        self.app_id.as_deref()
    }

    /// A variable from the environment the context saw (empty counts as unset).
    pub fn env(&self, key: &str) -> Option<&str> {
        self.env
            .get(key)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    /// The whole environment the context saw.
    pub fn env_all(&self) -> &BTreeMap<String, String> {
        &self.env
    }

    /// The home folder.
    pub fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    /// The one Steam install to use, when set.
    pub fn steam_root(&self) -> Option<&Path> {
        self.steam_root.as_deref()
    }

    /// The sandbox description file's path.
    pub fn flatpak_info(&self) -> &Path {
        &self.flatpak_info
    }

    /// The Steam Shortcut Standard config's path, when known.
    pub fn steam_config(&self) -> Option<&Path> {
        self.steam_config.as_deref()
    }

    /// Where the library keeps the user's answers, when known.
    pub fn state_dir(&self) -> Option<&Path> {
        self.state_dir.as_deref()
    }

    /// The app's name as users see it, when given.
    pub fn app_name(&self) -> Option<&str> {
        self.app_name.as_deref()
    }

    /// The locale given in the options, if any.
    pub fn locale(&self) -> Option<&str> {
        self.locale.as_deref()
    }

    /// Whether the app runs in a sandbox.
    pub fn sandbox(&self) -> Sandbox {
        self.sandbox
    }

    /// What the library is and sees: the P0 gate's answer.
    pub fn info(&self) -> Value {
        json!({
            "isd": crate::RESULT_FORMAT,
            "version": crate::VERSION,
            "abi": crate::ABI_VERSION,
            "app_id": self.app_id,
            "sandbox": self.sandbox.as_str(),
            "modules": crate::MODULES,
        })
    }
}

/// Flatpak's rule for application IDs: at least three dot-separated parts of `[A-Za-z0-9_-]`, none starting
/// with a digit, 255 bytes at most.
pub fn valid_app_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    id.len() <= 255
        && parts.len() >= 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && !p.starts_with(|c: char| c.is_ascii_digit())
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(json: &str) -> Context {
        Context::from_json(Some(json)).unwrap()
    }

    #[test]
    fn defaults_come_from_the_given_environment() {
        let c = ctx(
            r#"{"env": {"HOME": "/tmp/fake-home", "FLATPAK_ID": "io.github.stealthx3.example"}}"#,
        );
        assert_eq!(c.app_id(), Some("io.github.stealthx3.example"));
        assert_eq!(c.sandbox(), Sandbox::Flatpak);
        assert_eq!(
            c.steam_config(),
            Some(Path::new(
                "/app/share/io.github.stealthx3.example/steam/steam-shortcut.json"
            ))
        );
        assert_eq!(
            c.state_dir(),
            Some(Path::new(
                "/tmp/fake-home/.local/state/icesuite-desktop/io.github.stealthx3.example"
            ))
        );
    }

    #[test]
    fn no_sandbox_without_flatpak_id_or_info_file() {
        let c =
            ctx(r#"{"env": {}, "flatpak_info": "/nonexistent/flatpak-info", "app_id": "a.b.c"}"#);
        assert_eq!(c.sandbox(), Sandbox::None);
        assert_eq!(c.steam_config(), None);
        assert_eq!(c.state_dir(), None);
    }

    #[test]
    fn test_overrides_through_the_environment() {
        let c = ctx(
            r#"{"env": {"ICESUITE_DESKTOP_STEAM_ROOT": "/tmp/Steam", "ICESUITE_DESKTOP_FLATPAK_INFO": "/tmp/fi"}}"#,
        );
        assert_eq!(c.steam_root(), Some(Path::new("/tmp/Steam")));
        assert_eq!(c.flatpak_info(), Path::new("/tmp/fi"));
    }

    #[test]
    fn bad_options_are_errors() {
        assert!(Context::from_json(Some(r#"{"app_idd": "x"}"#)).is_err());
        assert!(Context::from_json(Some("{")).is_err());
        assert!(Context::from_json(Some(r#"{"app_id": "not-an-id"}"#)).is_err());
        assert!(Context::from_json(None).is_ok());
    }

    #[test]
    fn info_has_a_fixed_shape() {
        let c = ctx(
            r#"{"env": {}, "flatpak_info": "/nonexistent", "app_id": "io.github.stealthx3.example"}"#,
        );
        assert_eq!(
            serde_json::to_string(&c.info()).unwrap(),
            format!(
                r#"{{"isd":1,"version":"{}","abi":1,"app_id":"io.github.stealthx3.example","sandbox":"none","modules":["steam","session","windows","launch","sandbox"]}}"#,
                crate::VERSION
            )
        );
    }

    #[test]
    fn app_ids() {
        assert!(valid_app_id("io.github.stealthx3.icebreaker-client"));
        assert!(!valid_app_id("io.github"));
        assert!(!valid_app_id("io.1github.x"));
        assert!(!valid_app_id("io..x"));
    }
}
