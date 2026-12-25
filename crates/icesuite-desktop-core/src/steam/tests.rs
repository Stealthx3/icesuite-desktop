// SPDX-License-Identifier: LGPL-2.1-or-later
//! The library layer: the consent rules on top of the ported helper (parity itself is tests/parity).

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

const APP: &str = "io.github.stealthx3.example";

struct Fake {
    dir: PathBuf,
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A home with native Steam (account 12345), a package folder and a state folder.
fn fake(flatpak_steam: bool) -> Fake {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "isd-steam-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let root = if flatpak_steam {
        dir.join("home/.var/app/com.valvesoftware.Steam/data/Steam")
    } else {
        dir.join("home/.local/share/Steam")
    };
    fs::create_dir_all(root.join("userdata/12345/config")).unwrap();
    fs::create_dir_all(dir.join("pkg")).unwrap();
    for f in ["c.png", "h.png", "hero.png", "l.png", "i.png"] {
        fs::write(dir.join("pkg").join(f), f.as_bytes()).unwrap();
    }
    fs::write(
        dir.join("pkg/steam-shortcut.json"),
        format!(
            r#"{{"app_id": "{APP}", "name": "Example", "tags": ["IceSuite"], "art": {{"capsule": "c.png",
            "header": "h.png", "hero": "hero.png", "logo": "l.png", "icon": "i.png"}}}}"#
        ),
    )
    .unwrap();
    Fake { dir }
}

fn ctx(f: &Fake, sandboxed: bool) -> Context {
    let env = if sandboxed {
        format!(r#"{{"FLATPAK_ID": "{APP}"}}"#)
    } else {
        "{}".into()
    };
    Context::from_json(Some(&format!(
        r#"{{"app_id": "{APP}", "env": {env}, "home": {home:?}, "steam_config": {cfg:?},
            "state_dir": {state:?}, "flatpak_info": "/nonexistent"}}"#,
        home = f.dir.join("home"),
        cfg = f.dir.join("pkg/steam-shortcut.json"),
        state = f.dir.join("state"),
    )))
    .unwrap()
}

fn closed() -> Request {
    Request {
        user: None,
        steam_closed: true,
    }
}

#[test]
fn first_run_offer_once_and_not_now_remembered() {
    let f = fake(false);
    let c = ctx(&f, false);
    let s = status(&c).unwrap();
    assert_eq!(s["steam"], true);
    assert_eq!(s["offer"], true);
    assert_eq!(s["added"], false);
    decline_offer(&c).unwrap();
    assert_eq!(status(&c).unwrap()["offer"], false);
    // the actions stay available in settings
    assert_eq!(add(&c, &closed()).unwrap()["outcome"], "done");
}

#[test]
fn add_and_remove_need_steam_closed() {
    let f = fake(false);
    let c = ctx(&f, true);
    for r in [
        add(&c, &Request::default()).unwrap(),
        remove(&c, &Request::default()).unwrap(),
    ] {
        assert_eq!(r["outcome"], "steam_may_be_running");
        assert_eq!(r["steam_running"], J::Null); // the sandbox can't see host processes
    }
    assert!(
        !f.dir
            .join("home/.local/share/Steam/userdata/12345/config/shortcuts.vdf")
            .exists()
    );
    let r = add(&c, &closed()).unwrap();
    assert_eq!(r["outcome"], "done");
    assert_eq!(r["results"][0]["added"], true);
    let s = status(&c).unwrap();
    assert_eq!(
        (s["added"].clone(), s["offer"].clone()),
        (J::Bool(true), J::Bool(false))
    );
    assert_eq!(remove(&c, &closed()).unwrap()["outcome"], "done");
    assert_eq!(remove(&c, &closed()).unwrap()["outcome"], "nothing_to_do");
}

#[test]
fn new_art_is_reported_and_copied_only_on_request() {
    let f = fake(false);
    let c = ctx(&f, false);
    add(&c, &closed()).unwrap();
    assert_eq!(status(&c).unwrap()["art_update"], false);
    fs::write(f.dir.join("pkg/hero.png"), b"new hero").unwrap();
    let s = status(&c).unwrap();
    assert_eq!(s["art_update"], true);
    assert_eq!(s["installs"][0]["accounts"][0]["art_update"], true);
    let vdf = f
        .dir
        .join("home/.local/share/Steam/userdata/12345/config/shortcuts.vdf");
    let before = fs::read(&vdf).unwrap();
    let r = refresh_art(&c, &Request::default()).unwrap(); // no steam_closed needed
    assert_eq!(r["outcome"], "done");
    assert_eq!(
        fs::read(&vdf).unwrap(),
        before,
        "refresh touches only the art"
    );
    assert_eq!(status(&c).unwrap()["art_update"], false);
}

#[test]
fn flatpak_steam_command_is_shown() {
    let f = fake(true);
    let s = status(&ctx(&f, false)).unwrap();
    assert_eq!(s["flatpak_steam_command"], FLATPAK_STEAM_COMMAND);
    assert_eq!(s["installs"][0]["flatpak"], true);
}

#[test]
fn no_steam_in_a_sandbox_gives_the_access_command() {
    let f = fake(false);
    fs::remove_dir_all(f.dir.join("home/.local")).unwrap();
    let s = status(&ctx(&f, true)).unwrap();
    assert_eq!(s["steam"], false);
    assert_eq!(s["offer"], false);
    assert!(s["steam_access_command"].as_str().unwrap().ends_with(APP));
    assert_eq!(
        add(&ctx(&f, true), &closed()).unwrap()["outcome"],
        "no_steam"
    );
}

#[test]
fn bad_requests_and_missing_config() {
    assert!(Request::from_json(Some(r#"{"steam_closd": true}"#)).is_err());
    let c = Context::from_json(Some(r#"{"env": {}, "flatpak_info": "/nonexistent"}"#)).unwrap();
    assert!(status(&c).is_err());
}

#[test]
fn shortcut_ids_match_steam() {
    // zlib.crc32(b'"/usr/bin/flatpak"IceBreaker') | 0x80000000, from the Python helper
    assert_eq!(helper::crc32(b"123456789"), 0xcbf4_3926);
    assert_eq!(helper::pjoin("a/", "b"), "a/b");
    assert_eq!(helper::pjoin("a", "/b"), "/b");
}
