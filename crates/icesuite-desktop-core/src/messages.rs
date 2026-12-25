// SPDX-License-Identifier: LGPL-2.1-or-later
//! The shared wording: what every IceSuite app says for Add to Steam, the ask to quit Steam first, new art,
//! and a missing permission, in one catalog so the apps say the same thing. Harvested from IceBreaker's and
//! IceFin Player's texts (25 Dec 2026). English now; a locale with no catalog, or a key it lacks, falls back to
//! English.
//!
//! A message is a string or, where it counts something, `{"one": …, "other": …}` chosen by `n`.
//! Placeholders: `{app}` (the app's name), `{n}`, `{command}` (a command to show), `{feature}`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::Value;

use crate::context::{Context, Error};

const EN: &str = include_str!("../messages/en.json");

fn catalog(locale: &str) -> Option<&'static BTreeMap<String, Value>> {
    static EN_CAT: OnceLock<BTreeMap<String, Value>> = OnceLock::new();
    match locale {
        "en" => Some(
            EN_CAT.get_or_init(|| serde_json::from_str(EN).expect("messages/en.json is valid")),
        ),
        _ => None,
    }
}

/// The language part of a locale (`de_DE.UTF-8` → `de`).
pub fn language(locale: &str) -> String {
    locale
        .split(['_', '.', '@', '-'])
        .next()
        .unwrap_or("en")
        .to_ascii_lowercase()
}

/// The context's language: `LC_ALL`, `LC_MESSAGES`, `LANG`, else English.
pub fn context_language(ctx: &Context) -> String {
    ctx.locale()
        .map(str::to_string)
        .or_else(|| {
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .iter()
                .find_map(|k| ctx.env(k).map(str::to_string))
        })
        .map(|l| language(&l))
        .filter(|l| l != "c" && l != "posix")
        .unwrap_or_else(|| "en".into())
}

/// Arguments for a message. Every field is optional.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Args {
    /// `{app}`; default the context's `app_name`.
    pub app: Option<String>,
    /// `{n}`, and the plural choice.
    pub n: Option<i64>,
    /// `{command}`.
    pub command: Option<String>,
    /// `{feature}`.
    pub feature: Option<String>,
}

impl Args {
    /// Arguments from JSON; `None` or blank means none.
    pub fn from_json(text: Option<&str>) -> Result<Self, Error> {
        match text.map(str::trim) {
            None | Some("") => Ok(Self::default()),
            Some(t) => serde_json::from_str(t).map_err(|e| Error::new(format!("args: {e}"))),
        }
    }
}

fn lookup(lang: &str, key: &str) -> Option<&'static Value> {
    catalog(lang)
        .and_then(|c| c.get(key))
        .or_else(|| catalog("en").and_then(|c| c.get(key)))
}

/// A message with its placeholders filled in.
pub fn text(ctx: &Context, key: &str, args: &Args) -> Result<String, Error> {
    let v = lookup(&context_language(ctx), key)
        .ok_or_else(|| Error::new(format!("message: unknown key {key:?}")))?;
    let template = match v {
        Value::String(s) => s.as_str(),
        Value::Object(o) => {
            let which = if args.n == Some(1) { "one" } else { "other" };
            o.get(which).and_then(Value::as_str).unwrap_or_default()
        }
        _ => "",
    };
    let app = args.app.as_deref().or(ctx.app_name()).unwrap_or("This app");
    Ok(template
        .replace("{app}", app)
        .replace("{n}", &args.n.map(|n| n.to_string()).unwrap_or_default())
        .replace("{command}", args.command.as_deref().unwrap_or_default())
        .replace("{feature}", args.feature.as_deref().unwrap_or_default()))
}

/// Every key, in order (for apps that load the catalog at once, and for checks).
pub fn keys() -> Vec<&'static str> {
    catalog("en")
        .map(|c| c.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(opts: &str) -> Context {
        Context::from_json(Some(opts)).unwrap()
    }

    #[test]
    fn placeholders_and_plurals() {
        let c = ctx(r#"{"env": {}, "flatpak_info": "/x", "app_name": "IceBreaker"}"#);
        assert_eq!(
            text(&c, "steam.offer.title", &Args::default()).unwrap(),
            "Add IceBreaker to Steam?"
        );
        let one = Args {
            n: Some(1),
            ..Default::default()
        };
        let two = Args {
            n: Some(2),
            ..Default::default()
        };
        assert_eq!(
            text(&c, "steam.status.present", &one).unwrap(),
            "IceBreaker is in Steam (1 account)."
        );
        assert_eq!(
            text(&c, "steam.status.present", &two).unwrap(),
            "IceBreaker is in Steam (2 accounts)."
        );
        let cmd = Args {
            command: Some("flatpak override --user x".into()),
            ..Default::default()
        };
        assert!(
            text(&c, "steam.flatpak_permission", &cmd)
                .unwrap()
                .ends_with(": flatpak override --user x")
        );
        assert!(text(&c, "nope", &Args::default()).is_err());
    }

    #[test]
    fn languages_fall_back_to_english() {
        let c = ctx(r#"{"env": {"LANG": "de_DE.UTF-8"}, "flatpak_info": "/x"}"#);
        assert_eq!(context_language(&c), "de");
        assert_eq!(
            text(&c, "steam.offer.not_now", &Args::default()).unwrap(),
            "Not now"
        );
        assert_eq!(
            context_language(&ctx(
                r#"{"env": {"LANG": "C.UTF-8"}, "flatpak_info": "/x"}"#
            )),
            "en"
        );
        assert_eq!(language("pt-BR"), "pt");
    }

    #[test]
    fn every_message_is_a_string_or_a_plural_with_both_forms() {
        let c: BTreeMap<String, Value> = serde_json::from_str(EN).unwrap();
        for (k, v) in &c {
            match v {
                Value::String(s) => assert!(!s.is_empty(), "{k}"),
                Value::Object(o) => {
                    assert!(o.contains_key("one") && o.contains_key("other"), "{k}")
                }
                _ => panic!("{k}: neither a string nor a plural"),
            }
        }
        for f in crate::sandbox::BUILTIN {
            assert!(
                c.contains_key(&format!("sandbox.feature.{f}.title")),
                "{f} has no title"
            );
        }
    }
}
