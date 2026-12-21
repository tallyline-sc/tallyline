// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Records the release number reported by Cargo's compiler in the application.

use std::io::{self, Write};
use std::process::Command;

fn main() -> io::Result<()> {
    let compiler = std::env::var_os("RUSTC").ok_or_else(|| io::Error::other("missing RUSTC"))?;
    let output = Command::new(compiler).arg("--version").output()?;
    let line = std::str::from_utf8(&output.stdout).map_err(io::Error::other)?;
    let mut fields = line.split_ascii_whitespace();
    if !output.status.success() || fields.next() != Some("rustc") {
        return Err(io::Error::other("cannot identify the compiler"));
    }
    let version = fields
        .next()
        .filter(|value| *value == env!("CARGO_PKG_RUST_VERSION"))
        .ok_or_else(|| io::Error::other("compiler differs from the workspace pin"))?;
    let mut cargo = io::stdout().lock();
    writeln!(cargo, "cargo::rerun-if-env-changed=RUSTC")?;
    writeln!(cargo, "cargo::rustc-env=TALLYLINE_RUSTC_VERSION={version}")
}
