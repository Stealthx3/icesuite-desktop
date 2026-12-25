// SPDX-License-Identifier: LGPL-2.1-or-later
//! `icesuite-desktop`: the library from the command line.
//!
//!   icesuite-desktop info [--options JSON]      what the library is and sees (JSON)
//!   icesuite-desktop version

use std::process::ExitCode;

use icesuite_desktop_core::Context;

const USAGE: &str = "usage: icesuite-desktop info [--options JSON] | version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("version") => {
            println!("{}", icesuite_desktop_core::VERSION);
            ExitCode::SUCCESS
        }
        Some("info") => {
            let opts = match args.get(1).map(String::as_str) {
                None => None,
                Some("--options") if args.len() == 3 => Some(args[2].as_str()),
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
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
