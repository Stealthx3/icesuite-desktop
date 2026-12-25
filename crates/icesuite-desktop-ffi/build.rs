// SPDX-License-Identifier: LGPL-2.1-or-later
//! Sets the shared library's soname to `libicesuite_desktop.so.<ABI major>` on Linux.

fn main() {
    // Keep in step with ISD_ABI_VERSION in src/lib.rs. The target, not the host, decides.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libicesuite_desktop.so.1");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
