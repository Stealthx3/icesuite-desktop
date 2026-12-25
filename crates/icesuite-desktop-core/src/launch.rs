// SPDX-License-Identifier: LGPL-2.1-or-later
//! `launch`: starting a host program. Inside a Flatpak every command goes through `flatpak-spawn --host`,
//! with the working folder and the session's display and Steam Input variables ([`crate::session`]);
//! outside one it runs directly. Ported from IceBreaker's `HostShell`, `HostAppLaunch` and `HostGameProcess`.

use std::fs::OpenOptions;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::context::{Context, Error, Sandbox};
use crate::session;

/// What to start.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// The program and its arguments, as the host sees them.
    pub argv: Vec<String>,
    /// The working folder on the host.
    pub cwd: Option<String>,
    /// A Flatpak app to run instead of `argv[0]`: the command becomes `flatpak run <flatpak> argv…`.
    pub flatpak: Option<String>,
    /// Append the program's output to this file (inside the app's sandbox); default: discarded.
    pub log: Option<PathBuf>,
}

impl Request {
    /// A request from JSON.
    pub fn from_json(text: Option<&str>) -> Result<Self, Error> {
        let t = text
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| Error::new("request: missing"))?;
        let r: Self = serde_json::from_str(t).map_err(|e| Error::new(format!("request: {e}")))?;
        if r.argv.is_empty() && r.flatpak.is_none() {
            return Err(Error::new("request: argv is empty"));
        }
        if let Some(id) = &r.flatpak
            && !crate::context::valid_app_id(id)
        {
            return Err(Error::new(format!(
                "request: flatpak {id:?} is not an application ID"
            )));
        }
        Ok(r)
    }
}

/// The command that would run, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The full command line.
    pub argv: Vec<String>,
    /// The working folder to set on the child (outside a sandbox only; inside, it's `--directory`).
    pub cwd: Option<String>,
    /// `flatpak-spawn` or `direct`.
    pub via: &'static str,
}

impl Plan {
    /// As JSON.
    pub fn to_json(&self) -> Value {
        json!({"isd": crate::RESULT_FORMAT, "argv": self.argv, "cwd": self.cwd, "via": self.via})
    }
}

/// The command for a request, without running it (IceBreaker's `HostShell.hostCommand` with the session's
/// spawn options).
pub fn plan(ctx: &Context, req: &Request) -> Plan {
    let mut args: Vec<String> = Vec::new();
    if let Some(id) = &req.flatpak {
        args.extend(["flatpak".to_string(), "run".to_string(), id.clone()]);
    }
    args.extend(req.argv.iter().cloned());
    if ctx.sandbox() == Sandbox::Flatpak {
        let mut argv = vec!["flatpak-spawn".to_string(), "--host".to_string()];
        if let Some(d) = &req.cwd {
            argv.push(format!("--directory={d}"));
        }
        argv.extend(session::spawn_options(ctx));
        argv.extend(args);
        Plan {
            argv,
            cwd: None,
            via: "flatpak-spawn",
        }
    } else {
        Plan {
            argv: args,
            cwd: req.cwd.clone(),
            via: "direct",
        }
    }
}

/// A started host program. Dropping it doesn't stop the program; a thread reaps it when it exits.
pub struct Process {
    pid: u32,
    child: Arc<Mutex<Option<Child>>>,
    exit: Arc<Mutex<Option<i32>>>,
}

/// The exit status as one number: the code, or 128 + the signal, as shells report it.
fn code_of(status: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(s) = status.signal() {
            return 128 + s;
        }
    }
    status.code().unwrap_or(-1)
}

impl Process {
    /// The process ID (of `flatpak-spawn` inside a sandbox).
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// The exit status if it has exited, waiting up to `timeout` (zero: don't wait).
    pub fn wait(&self, timeout: Duration) -> Option<i32> {
        let end = Instant::now() + timeout;
        loop {
            if let Some(c) = *self.exit.lock().unwrap_or_else(|e| e.into_inner()) {
                return Some(c);
            }
            {
                let mut g = self.child.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(child) = g.as_mut()
                    && let Ok(Some(st)) = child.try_wait()
                {
                    let c = code_of(st);
                    *self.exit.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
                    *g = None;
                    return Some(c);
                }
            }
            if Instant::now() >= end {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20).min(end - Instant::now()));
        }
    }

    /// Asks the program to stop (SIGTERM; `flatpak-spawn` passes it on to the host process).
    pub fn terminate(&self) -> bool {
        let g = self.child.lock().unwrap_or_else(|e| e.into_inner());
        match g.as_ref() {
            Some(c) => signal(c.id(), 15),
            None => false,
        }
    }
}

#[cfg(unix)]
fn signal(pid: u32, sig: i32) -> bool {
    // No libc crate: the shell's kill is enough for SIGTERM, and keeps this crate free of unsafe.
    Command::new("kill")
        .arg(format!("-{sig}"))
        .arg(pid.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(not(unix))]
fn signal(_pid: u32, _sig: i32) -> bool {
    false
}

impl Drop for Process {
    fn drop(&mut self) {
        let child = self.child.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(mut c) = child {
            // Reap it whenever it exits, so it never lingers as a zombie.
            std::thread::spawn(move || {
                let _ = c.wait();
            });
        }
    }
}

/// Starts the request's program on the host.
pub fn start(ctx: &Context, req: &Request) -> Result<(Plan, Process), Error> {
    let p = plan(ctx, req);
    let (prog, rest) = p
        .argv
        .split_first()
        .ok_or_else(|| Error::new("launch: empty command"))?;
    let mut cmd = Command::new(prog);
    cmd.args(rest)
        .env_clear()
        .envs(ctx.env_all())
        .stdin(Stdio::null());
    if let Some(d) = &p.cwd {
        cmd.current_dir(d);
    }
    match &req.log {
        Some(path) => {
            let f = OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .map_err(|e| Error::new(format!("launch: log {}: {e}", path.display())))?;
            let f2 = f
                .try_clone()
                .map_err(|e| Error::new(format!("launch: log: {e}")))?;
            cmd.stdout(f).stderr(f2);
        }
        None => {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }
    let child = cmd
        .spawn()
        .map_err(|e| Error::new(format!("launch: {prog}: {e}")))?;
    let pid = child.id();
    Ok((
        p,
        Process {
            pid,
            child: Arc::new(Mutex::new(Some(child))),
            exit: Arc::new(Mutex::new(None)),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(sandboxed: bool, extra: &str) -> Context {
        let env = if sandboxed {
            format!(
                r#"{{"FLATPAK_ID": "io.github.stealthx3.example", "PATH": "/usr/bin:/bin"{extra}}}"#
            )
        } else {
            format!(r#"{{"PATH": "/usr/bin:/bin"{extra}}}"#)
        };
        Context::from_json(Some(&format!(
            r#"{{"env": {env}, "flatpak_info": "/nonexistent"}}"#
        )))
        .unwrap()
    }

    fn req(json: &str) -> Request {
        Request::from_json(Some(json)).unwrap()
    }

    #[test]
    fn outside_a_sandbox_it_runs_directly() {
        let p = plan(
            &ctx(false, ""),
            &req(r#"{"argv": ["retroarch", "-L", "c.so", "r.gb"], "cwd": "/roms"}"#),
        );
        assert_eq!(p.argv, ["retroarch", "-L", "c.so", "r.gb"]);
        assert_eq!((p.cwd.as_deref(), p.via), (Some("/roms"), "direct"));
    }

    #[test]
    fn inside_a_sandbox_it_goes_through_flatpak_spawn_with_the_session() {
        let c = ctx(
            true,
            r#", "XDG_CURRENT_DESKTOP": "gamescope", "DISPLAY": ":1", "SteamGameId": "7""#,
        );
        let p = plan(
            &c,
            &req(
                r#"{"argv": ["-b", "-e", "/roms/g.rvz"], "flatpak": "org.DolphinEmu.dolphin-emu", "cwd": "/roms"}"#,
            ),
        );
        assert_eq!(
            p.argv,
            [
                "flatpak-spawn",
                "--host",
                "--directory=/roms",
                "--env=DISPLAY=:1",
                "--env=SteamGameId=7",
                "--unset-env=WAYLAND_DISPLAY",
                "flatpak",
                "run",
                "org.DolphinEmu.dolphin-emu",
                "-b",
                "-e",
                "/roms/g.rvz",
            ]
        );
        assert_eq!((p.cwd, p.via), (None, "flatpak-spawn"));
    }

    #[test]
    fn bad_requests() {
        assert!(Request::from_json(Some(r#"{"argv": []}"#)).is_err());
        assert!(Request::from_json(Some(r#"{"argv": ["x"], "flatpak": "nope"}"#)).is_err());
        assert!(Request::from_json(None).is_err());
    }

    #[test]
    fn start_wait_and_terminate() {
        let c = ctx(false, "");
        let (_, p) = start(&c, &req(r#"{"argv": ["sh", "-c", "exit 3"]}"#)).unwrap();
        assert_eq!(p.wait(Duration::from_secs(5)), Some(3));
        let (_, p) = start(&c, &req(r#"{"argv": ["sleep", "30"]}"#)).unwrap();
        assert_eq!(p.wait(Duration::ZERO), None);
        assert!(p.terminate());
        assert_eq!(p.wait(Duration::from_secs(5)), Some(128 + 15));
        assert!(start(&c, &req(r#"{"argv": ["/nonexistent/program"]}"#)).is_err());
    }

    #[test]
    fn output_goes_to_the_log() {
        let log = std::env::temp_dir().join(format!("isd-launch-{}.log", std::process::id()));
        let _ = std::fs::remove_file(&log);
        let c = ctx(false, "");
        let r = Request {
            argv: vec!["sh".into(), "-c".into(), "echo hi; echo err >&2".into()],
            log: Some(log.clone()),
            ..Default::default()
        };
        let (_, p) = start(&c, &r).unwrap();
        assert_eq!(p.wait(Duration::from_secs(5)), Some(0));
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.contains("hi") && text.contains("err"));
        let _ = std::fs::remove_file(&log);
    }
}
