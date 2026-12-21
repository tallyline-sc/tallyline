// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks the private installer's refusal of non-protocol invocations.

use std::io;
use std::process::Command;

#[test]
fn rejects_an_attempt_to_choose_another_product() -> io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_tallyline-msi-path"))
        .args(["--id", "ForeignProduct"])
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("ForeignProduct"));
    Ok(())
}
