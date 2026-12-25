// SPDX-License-Identifier: LGPL-2.1-or-later
//! icesuite-desktop: the layer between an IceSuite app and its desktop.
//!
//! Every call takes a [`Context`], which holds the app's identity and a snapshot of the environment taken
//! when it was made, and returns plain data. Nothing here draws an interface or acts without being asked.
//! The C ABI (`icesuite-desktop-ffi`) and the command (`icesuite-desktop-cli`) are thin layers over this
//! crate.
//!
//! Modules (the plan's names): `steam` (P1), `session`, `windows`, `launch` (P2), `sandbox` (P3).

pub mod context;
pub mod launch;
pub mod messages;
pub mod pyjson;
pub mod sandbox;
pub mod session;
pub mod steam;
pub mod window_tag;

pub use context::{Context, Error, Options, Sandbox};

/// The library's release version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The C ABI's major version (the soname's number).
pub const ABI_VERSION: u32 = 1;

/// The result format's version, carried as `"isd"` in every result object. It grows only by adding fields.
pub const RESULT_FORMAT: u32 = 1;

/// The modules, in the plan's names.
pub const MODULES: [&str; 5] = ["steam", "session", "windows", "launch", "sandbox"];
