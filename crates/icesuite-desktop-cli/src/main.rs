// SPDX-License-Identifier: LGPL-2.1-or-later
//! `icesuite-desktop`: the library from the command line.
//!
//!   icesuite-desktop info [--options JSON]      what the library is and sees (JSON)
//!   icesuite-desktop version
//!   icesuite-desktop steam add|refresh|remove|status --config FILE [--user ID] [--steam-root DIR] [--yes]
//!   icesuite-desktop session                    the session as this process sees it (JSON)
//!   icesuite-desktop windows-tag [--seconds N]  tag new windows for N seconds (default 10); prints the count
//!   icesuite-desktop launch [--plan] JSON       start (or only plan) a host launch; waits and prints its status
//!   icesuite-desktop sandbox permissions | check FEATURE   the sandbox's permissions, or one feature (JSON)
//!   icesuite-desktop message KEY [ARGS_JSON]   one message from the shared wording
//!   icesuite-desktop app-steam status|add|refresh|remove|decline [--options JSON] [--steam-closed] [--user ID]
//!
//! `app-steam` makes the library's own calls, as an app does (`isd_steam_*`): the consent rules apply and
//! the result is the library's JSON. The real-Steam lab check uses it.
//!
//! `steam` is the Python helper's command line (`add_to_steam.py`, Steam Shortcut Standard v1): the same
//! options, JSON output and exit codes (0 done, 1 nothing to do, 2 usage or config error, 3 Steam may be
//! running and `--yes` was not given), so it can stand in for the helper.

use std::io::Write;
use std::process::ExitCode;

use icesuite_desktop_core::Context;
use icesuite_desktop_core::steam::helper::{self, Op};

const USAGE: &str = "usage: icesuite-desktop info [--options JSON] | version | session | windows-tag [--seconds N] | launch [--plan] REQUEST_JSON | sandbox permissions|check FEATURE | message KEY [ARGS_JSON] | steam ... | app-steam ...";
const STEAM_USAGE: &str = "usage: icesuite-desktop steam [-h] --config CONFIG [--user USER] [--steam-root STEAM_ROOT] [--yes]\n                              {add,refresh,remove,status}";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("version") => {
            println!("{}", icesuite_desktop_core::VERSION);
            ExitCode::SUCCESS
        }
        Some("info") => info(&args[1..]),
        Some("steam") => steam(&args[1..]),
        Some("session") => session_cmd(),
        Some("windows-tag") => windows_tag(&args[1..]),
        Some("launch") => launch_cmd(&args[1..]),
        Some("sandbox") => sandbox_cmd(&args[1..]),
        Some("message") => message_cmd(&args[1..]),
        Some("app-steam") => app_steam(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn info(args: &[String]) -> ExitCode {
    let opts = match args {
        [] => None,
        [flag, json] if flag == "--options" => Some(json.as_str()),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match Context::from_json(opts) {
        Ok(c) => {
            println!("{}", c.info());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            ExitCode::from(2)
        }
    }
}

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("{STEAM_USAGE}\nicesuite-desktop steam: error: {msg}");
    ExitCode::from(2)
}

/// Parsed as argparse parses the helper's arguments: options anywhere, `--opt=value`, unique prefixes.
fn steam(args: &[String]) -> ExitCode {
    const LONG: [&str; 5] = ["--config", "--user", "--steam-root", "--yes", "--help"];
    let (mut op, mut config, mut user, mut root, mut yes) = (None, None, None, None, false);
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        i += 1;
        if a == "-h" || (a.starts_with("--") && a.len() > 2) {
            let (name, inline) = match a.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (a.as_str(), None),
            };
            let name = if name == "-h" {
                "--help"
            } else {
                let hits: Vec<&str> = LONG
                    .iter()
                    .copied()
                    .filter(|l| l.starts_with(name))
                    .collect();
                match (LONG.contains(&name), hits.as_slice()) {
                    (true, _) => name,
                    (false, [one]) => one,
                    (false, []) => return usage_error(&format!("unrecognized arguments: {a}")),
                    (false, _) => {
                        return usage_error(&format!(
                            "ambiguous option: {name} could match {}",
                            hits.join(", ")
                        ));
                    }
                }
            };
            match name {
                "--help" => {
                    println!("{STEAM_USAGE}");
                    return ExitCode::SUCCESS;
                }
                "--yes" => {
                    if inline.is_some() {
                        return usage_error("argument --yes: ignored explicit argument");
                    }
                    yes = true;
                }
                _ => {
                    let v = match inline {
                        Some(v) => v,
                        None => match args.get(i) {
                            Some(v) if !(v.starts_with('-') && v.len() > 1) => {
                                i += 1;
                                v.clone()
                            }
                            _ => {
                                return usage_error(&format!(
                                    "argument {name}: expected one argument"
                                ));
                            }
                        },
                    };
                    match name {
                        "--config" => config = Some(v),
                        "--user" => user = Some(v),
                        _ => root = Some(v),
                    }
                }
            }
        } else if op.is_none() {
            match Op::parse(a) {
                Some(o) => op = Some(o),
                None => {
                    return usage_error(&format!(
                        "argument op: invalid choice: '{a}' (choose from add, refresh, remove, status)"
                    ));
                }
            }
        } else {
            return usage_error(&format!("unrecognized arguments: {a}"));
        }
    }
    let mut missing = Vec::new();
    if op.is_none() {
        missing.push("op");
    }
    if config.is_none() {
        missing.push("--config");
    }
    let (Some(op), Some(config)) = (op, config) else {
        return usage_error(&format!(
            "the following arguments are required: {}",
            missing.join(", ")
        ));
    };
    let ctx = match Context::new(Default::default()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            return ExitCode::from(2);
        }
    };
    let run = helper::main(&ctx, op, &config, user.as_deref(), root.as_deref(), yes);
    let _ = std::io::stdout().write_all(run.stdout.as_bytes());
    let _ = std::io::stderr().write_all(run.stderr.as_bytes());
    ExitCode::from(run.code)
}

fn session_cmd() -> ExitCode {
    match Context::new(Default::default()) {
        Ok(c) => {
            println!("{}", icesuite_desktop_core::session::info(&c, false, None));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            ExitCode::from(2)
        }
    }
}

fn windows_tag(args: &[String]) -> ExitCode {
    use icesuite_desktop_core::window_tag;
    let secs: u64 = match args {
        [] => 10,
        [f, n] if f == "--seconds" => match n.parse() {
            Ok(n) => n,
            Err(_) => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let r = Context::new(Default::default())
        .and_then(|c| window_tag::start(&c, &window_tag::Request::default()));
    match r {
        Ok(mut t) => {
            println!(
                "{{\"active\": {}, \"steam_app_id\": {}}}",
                t.active(),
                t.app_id().map_or("null".into(), |n| n.to_string())
            );
            std::thread::sleep(std::time::Duration::from_secs(secs));
            let n = t.tagged();
            t.stop();
            println!("{{\"tagged\": {n}}}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            ExitCode::from(1)
        }
    }
}

fn launch_cmd(args: &[String]) -> ExitCode {
    use icesuite_desktop_core::launch;
    let (plan_only, json) = match args {
        [f, j] if f == "--plan" => (true, j),
        [j] => (false, j),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let r = Context::new(Default::default()).and_then(|c| {
        let req = launch::Request::from_json(Some(json))?;
        if plan_only {
            return Ok(launch::plan(&c, &req).to_json());
        }
        let (plan, p) = launch::start(&c, &req)?;
        let code = p.wait(std::time::Duration::from_secs(u64::MAX / 4));
        let mut v = plan.to_json();
        v["pid"] = serde_json::json!(p.pid());
        v["exit"] = serde_json::json!(code);
        Ok(v)
    });
    match r {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            ExitCode::from(1)
        }
    }
}

/// The library's steam calls, as an app makes them.
fn app_steam(args: &[String]) -> ExitCode {
    use icesuite_desktop_core::steam;
    let usage = "usage: icesuite-desktop app-steam status|add|refresh|remove|decline [--options JSON] [--steam-closed] [--user ID]";
    let (mut opts, mut closed, mut user, mut op) = (None, false, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--options" => opts = it.next().cloned(),
            "--steam-closed" => closed = true,
            "--user" => user = it.next().cloned(),
            "status" | "add" | "refresh" | "remove" | "decline" if op.is_none() => {
                op = Some(a.clone())
            }
            _ => {
                eprintln!("{usage}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(op) = op else {
        eprintln!("{usage}");
        return ExitCode::from(2);
    };
    let ctx = match Context::from_json(opts.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            return ExitCode::from(2);
        }
    };
    let req = steam::Request {
        user,
        steam_closed: closed,
    };
    let r = match op.as_str() {
        "status" => steam::status(&ctx),
        "add" => steam::add(&ctx, &req),
        "refresh" => steam::refresh_art(&ctx, &req),
        "remove" => steam::remove(&ctx, &req),
        _ => steam::decline_offer(&ctx)
            .map(|()| serde_json::json!({"isd": 1, "offer_declined": true})),
    };
    match r {
        Ok(v) => {
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            ExitCode::from(1)
        }
    }
}

fn sandbox_cmd(args: &[String]) -> ExitCode {
    use icesuite_desktop_core::sandbox;
    let ctx = match Context::new(Default::default()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            return ExitCode::from(2);
        }
    };
    let r = match args {
        [p] if p == "permissions" => Ok(sandbox::permissions(&ctx)),
        [c, f] if c == "check" => sandbox::check(&ctx, f),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match r {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            ExitCode::from(1)
        }
    }
}

fn message_cmd(args: &[String]) -> ExitCode {
    use icesuite_desktop_core::messages;
    let (key, a) = match args {
        [k] => (k, None),
        [k, a] => (k, Some(a.as_str())),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let r = Context::new(Default::default())
        .and_then(|c| messages::Args::from_json(a).and_then(|a| messages::text(&c, key, &a)));
    match r {
        Ok(t) => {
            println!("{t}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("icesuite-desktop: {e}");
            ExitCode::from(1)
        }
    }
}
