// SPDX-License-Identifier: LGPL-2.1-or-later
//! `windows` (the plan's name): under Gamescope, every top-level window that appears on the app's display
//! during a launch gets the app's Steam app ID as `STEAM_GAME`, the property Gamescope reads to treat a
//! window as part of the app's launch, so a launched game isn't hidden behind the app. Windows present when
//! tagging starts, and windows that already have a `STEAM_GAME` of their own, are left alone. Ported from
//! IceBreaker's `GameModeWindowTagger` (which polls every 250 ms through libxcb), on x11rb.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use serde::Deserialize;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode, Window};
use x11rb::wrapper::ConnectionExt as _;

use crate::context::{Context, Error};
use crate::session;

const POLL: Duration = Duration::from_millis(250);

/// Options for [`start`]. Every field is optional.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// The app ID to tag with; default the session's (`SteamAppId` under Gamescope).
    pub steam_app_id: Option<u32>,
    /// The X display; default `DISPLAY` from the context.
    pub display: Option<String>,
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

/// A running tagger. Stopping (or dropping) it ends the thread.
pub struct Tagger {
    stop: Arc<AtomicBool>,
    tagged: Arc<AtomicUsize>,
    thread: Option<JoinHandle<()>>,
    app_id: Option<u32>,
}

impl Tagger {
    /// Whether it is tagging (false outside Gamescope, without an app ID, or with no X display).
    pub fn active(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// The app ID it tags with.
    pub fn app_id(&self) -> Option<u32> {
        self.app_id
    }

    /// How many windows it has tagged so far.
    pub fn tagged(&self) -> usize {
        self.tagged.load(Ordering::Relaxed)
    }

    /// Stops tagging and waits for the thread (at most one poll interval).
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Tagger {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Starts tagging new windows. Outside Gamescope or without an app ID it returns an inactive tagger, as
/// IceBreaker does nothing there; an X connection that fails is an error.
pub fn start(ctx: &Context, req: &Request) -> Result<Tagger, Error> {
    let app_id = req
        .steam_app_id
        .filter(|&n| n >= 1)
        .or_else(|| session::steam_app_id(ctx));
    let mut t = Tagger {
        stop: Arc::new(AtomicBool::new(false)),
        tagged: Arc::new(AtomicUsize::new(0)),
        thread: None,
        app_id,
    };
    let Some(id) = app_id else { return Ok(t) };
    if req.steam_app_id.is_none() && !session::is_gamescope(ctx) {
        return Ok(t);
    }
    let display = req
        .display
        .clone()
        .or_else(|| ctx.env("DISPLAY").map(str::to_string));
    let (conn, screen) = x11rb::connect(display.as_deref())
        .map_err(|e| Error::new(format!("windows: X display: {e}")))?;
    let root = conn
        .setup()
        .roots
        .get(screen)
        .map(|s| s.root)
        .ok_or_else(|| Error::new("windows: no X screen"))?;
    let atom = conn
        .intern_atom(false, b"STEAM_GAME")
        .map_err(|e| Error::new(format!("windows: {e}")))?
        .reply()
        .map_err(|e| Error::new(format!("windows: {e}")))?
        .atom;
    let baseline: HashSet<Window> = children(&conn, root).into_iter().collect();
    let (stop, tagged) = (t.stop.clone(), t.tagged.clone());
    t.thread = Some(
        std::thread::Builder::new()
            .name("isd-window-tag".into())
            .spawn(move || {
                let mut handled = HashSet::new();
                while !stop.load(Ordering::Relaxed) {
                    let fresh: Vec<Window> = children(&conn, root)
                        .into_iter()
                        .filter(|w| !baseline.contains(w) && !handled.contains(w))
                        .collect();
                    for &w in &fresh {
                        handled.insert(w);
                        if !has_property(&conn, w, atom)
                            && conn
                                .change_property32(
                                    PropMode::REPLACE,
                                    w,
                                    atom,
                                    AtomEnum::CARDINAL,
                                    &[id],
                                )
                                .is_ok()
                        {
                            tagged.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    if !fresh.is_empty() && conn.flush().is_err() {
                        return;
                    }
                    // drain events and errors (a window that vanished before we tagged it)
                    while let Ok(Some(_)) = conn.poll_for_event() {}
                    std::thread::sleep(POLL);
                }
            })
            .map_err(|e| Error::new(format!("windows: {e}")))?,
    );
    Ok(t)
}

fn children(conn: &impl Connection, root: Window) -> Vec<Window> {
    conn.query_tree(root)
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.children)
        .unwrap_or_default()
}

/// Whether the window has the property; a window we can't ask counts as having it (left alone).
fn has_property(conn: &impl Connection, w: Window, atom: u32) -> bool {
    match conn
        .get_property(false, w, atom, AtomEnum::ANY, 0, 1)
        .ok()
        .and_then(|c| c.reply().ok())
    {
        Some(r) => r.type_ != u32::from(AtomEnum::NONE),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(env: &str) -> Context {
        Context::from_json(Some(&format!(
            r#"{{"env": {env}, "flatpak_info": "/nonexistent"}}"#
        )))
        .unwrap()
    }

    #[test]
    fn inactive_outside_gamescope_or_without_an_app_id() {
        let t = start(
            &ctx(r#"{"SteamAppId": "5", "DISPLAY": ":99"}"#),
            &Request::default(),
        )
        .unwrap();
        assert!(!t.active());
        let t = start(
            &ctx(r#"{"XDG_CURRENT_DESKTOP": "gamescope"}"#),
            &Request::default(),
        )
        .unwrap();
        assert!(!t.active());
        assert_eq!(t.app_id(), None);
    }

    #[test]
    fn no_display_is_an_error() {
        let c =
            ctx(r#"{"XDG_CURRENT_DESKTOP": "gamescope", "SteamAppId": "5", "DISPLAY": ":987"}"#);
        assert!(start(&c, &Request::default()).is_err());
    }
}
