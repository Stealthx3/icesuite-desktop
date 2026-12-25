// SPDX-License-Identifier: LGPL-2.1-or-later
//! IceBreaker's `FlatpakInfoTest` and `FlatpakFilesystemsTest`, case for case, with IceBreaker's permissions
//! written as specs (its `SandboxPermission` enum and `FlatpakInfo` folder lists, 25 Dec 2026).

use super::*;

const HOME: &str = "/tmp/fake-home/tester";

const EMULATOR_FOLDERS: [&str; 23] = [
    "~/Emulation",
    "~/.var/app/org.libretro.RetroArch",
    "~/.var/app/org.DolphinEmu.dolphin-emu",
    "~/.var/app/info.cemu.Cemu",
    "~/.var/app/org.azahar_emu.Azahar",
    "~/.var/app/io.github.ryubing.Ryujinx",
    "~/.var/app/dev.eden_emu.eden",
    "~/.var/app/org.duckstation.DuckStation",
    "~/.var/app/net.pcsx2.PCSX2",
    "~/.var/app/org.ppsspp.PPSSPP",
    "~/.var/app/net.rpcs3.RPCS3",
    "xdg-config/retroarch",
    "xdg-config/Ryujinx",
    "xdg-config/PCSX2",
    "xdg-config/ppsspp",
    "xdg-config/rpcs3",
    "xdg-data/Cemu",
    "xdg-data/azahar-emu",
    "xdg-data/eden",
    "xdg-data/duckstation",
    "xdg-data/Vita3K",
    "xdg-data/dolphin-emu",
    "~/.dolphin-emu",
];

/// IceBreaker's eleven permissions.
fn icebreaker() -> Vec<Spec> {
    let mut v = vec![
        Spec {
            name: "games_folder".into(),
            filesystems: vec!["~/Games/IceBreaker:create".into()],
            ..Default::default()
        },
        Spec {
            name: "emulator_folders".into(),
            filesystems: s(&EMULATOR_FOLDERS),
            ..Default::default()
        },
    ];
    for n in [
        "steam",
        "host_launch",
        "notifications",
        "screenshots",
        "controllers",
        "network",
        "audio",
        "gpu",
        "display",
    ] {
        v.push(builtin(n).unwrap());
    }
    v
}

fn report(info: &str) -> BTreeMap<String, Check> {
    let i = Info::parse(info);
    icebreaker()
        .iter()
        .map(|sp| (sp.name.clone(), check_info(&i, sp, HOME)))
        .collect()
}

fn info(filesystems: &str, bus: &str) -> String {
    format!(
        "[Application]\nname=io.github.stealthx3.icebreaker-client\n\n[Context]\nshared=network;ipc;\nsockets=x11;wayland;pulseaudio;\n\
         devices=dri;all;\nfilesystems={filesystems}\n\n[Session Bus Policy]\n{bus}\n"
    )
}

fn full() -> String {
    let mut v = vec!["~/Games/IceBreaker:create".to_string()];
    v.extend(STEAM_FOLDERS.iter().map(|f| format!("{f}:rw")));
    v.extend(EMULATOR_FOLDERS.iter().map(|f| f.to_string()));
    v.join(";") + ";"
}

const TALK: &str = "org.freedesktop.Flatpak=talk";

#[test]
fn the_shipped_manifest_grants_everything() {
    let r = report(&info(&full(), TALK));
    assert!(r.values().all(|c| c.granted), "missing: {r:?}");
}

#[test]
fn a_revoked_folder_and_bus_name_show_as_missing_with_their_flags() {
    let r = report(&info(
        &full().replace("~/.var/app/net.pcsx2.PCSX2;", ""),
        "",
    ));
    assert!(!r["emulator_folders"].granted);
    assert_eq!(
        r["emulator_folders"].missing,
        ["--filesystem=~/.var/app/net.pcsx2.PCSX2"]
    );
    assert!(!r["host_launch"].granted);
    assert!(r["games_folder"].granted);
}

#[test]
fn home_access_covers_the_games_folder() {
    let r = report(&info("home;", TALK));
    assert!(r["games_folder"].granted);
    assert!(!r["emulator_folders"].granted);
}

#[test]
fn a_missing_steam_folder_shows_its_own_fix() {
    let r = report(&info(
        &full().replace("~/.var/app/com.valvesoftware.Steam:rw;", ""),
        TALK,
    ));
    assert!(!r["steam"].granted);
    assert_eq!(
        r["steam"].missing,
        ["--filesystem=~/.var/app/com.valvesoftware.Steam:rw"]
    );
}

#[test]
fn portals_are_always_available() {
    let r = report(&info("", TALK));
    assert!(r["notifications"].granted && r["screenshots"].granted);
}

#[test]
fn the_fix_command_names_the_app() {
    assert_eq!(
        override_command(
            &["--talk-name=org.freedesktop.Flatpak".into()],
            "io.github.stealthx3.icebreaker-client"
        ),
        "flatpak override --user --talk-name=org.freedesktop.Flatpak io.github.stealthx3.icebreaker-client"
    );
}

#[test]
fn the_host_view_of_a_granted_override_reads_as_granted() {
    let r = report(&info("~/Games/IceBreaker:create;", TALK));
    assert!(r["host_launch"].granted);
    assert_eq!(
        override_command(
            &["--device=all".into()],
            "io.github.stealthx3.icebreaker-client"
        ),
        "flatpak override --user --device=all io.github.stealthx3.icebreaker-client"
    );
}

// ---- FlatpakFilesystemsTest (IceBreaker uses another fake home there; any home works the same)

const PAT: &str = "/tmp/fake-home/pat";

fn folder() -> String {
    format!("{PAT}/Games/Argosy")
}

#[test]
fn parses_the_filesystems_line() {
    let i = Info::parse(
        "[Context]\nshared=network;\nfilesystems=xdg-run/pipewire-0;host;~/Games:ro;\n",
    );
    assert_eq!(
        i.list("filesystems"),
        ["xdg-run/pipewire-0", "host", "~/Games:ro"]
    );
}

#[test]
fn host_home_and_parent_folders_cover_the_games_folder() {
    assert!(covers(&s(&["host"]), &folder(), PAT));
    assert!(covers(&s(&["home"]), &folder(), PAT));
    assert!(covers(&s(&["~/Games:ro"]), &folder(), PAT));
    assert!(covers(&[format!("{PAT}/Games/Argosy/")], &folder(), PAT));
}

#[test]
fn siblings_xdg_names_and_negations_do_not() {
    assert!(!covers(&s(&["~/Games/ArgosyOld"]), &folder(), PAT));
    assert!(!covers(&s(&["xdg-download"]), &folder(), PAT));
    assert!(!covers(&[], &folder(), PAT));
    assert!(!covers(&s(&["home", "!~/Games"]), &folder(), PAT));
}

// ---- the library's own calls

#[test]
fn outside_a_sandbox_everything_is_granted() {
    let c = Context::from_json(Some(r#"{"env": {}, "flatpak_info": "/nonexistent"}"#)).unwrap();
    let v = check(&c, "steam").unwrap();
    assert_eq!(
        (v["sandboxed"].clone(), v["granted"].clone()),
        (json!(false), json!(true))
    );
    assert_eq!(permissions(&c)["sandboxed"], false);
}

#[test]
fn features_by_name_or_spec() {
    assert!(spec_from("host_launch").is_ok());
    assert!(spec_from("teleport").is_err());
    assert_eq!(
        spec_from(r#"{"name": "games", "filesystems": ["~/Games:create"]}"#)
            .unwrap()
            .filesystems,
        ["~/Games:create"]
    );
    assert!(spec_from(r#"{"name": ""}"#).is_err());
    assert!(spec_from(r#"{"name": "x", "folders": []}"#).is_err());
}

#[test]
fn read_only_access_does_not_satisfy_a_feature_that_writes() {
    let i = Info::parse(&info(
        "~/.steam:ro;~/.var/app/com.valvesoftware.Steam:rw;",
        TALK,
    ));
    let c = check_info(&i, &builtin("steam").unwrap(), HOME);
    assert_eq!(
        c.missing,
        ["--filesystem=~/.steam:rw", "--filesystem=~/.steam/steam:rw"]
    );
    let ro_ok = Spec {
        name: "read".into(),
        filesystems: vec!["~/.steam".into()],
        ..Default::default()
    };
    assert!(check_info(&i, &ro_ok, HOME).granted);
}
