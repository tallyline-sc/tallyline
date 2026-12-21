// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exclusive temporary directories for file adapter tests.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process;

const PREFIX: &str = "tallyline-file-test-";
const MAX_ATTEMPTS: u32 = 100;

/// Reserves a fresh directory directly under the Cargo test root.
pub(crate) fn directory(label: &str) -> io::Result<PathBuf> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"));
    for attempt in 0..MAX_ATTEMPTS {
        let directory = root.join(format!("{PREFIX}{}-{label}-{attempt}", process::id()));
        match fs::create_dir(&directory) {
            Ok(()) => return Ok(directory),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other(
        "cannot reserve an exclusive test directory",
    ))
}

/// Removes only the named fixture under the current test root.
pub(crate) fn remove_directory(directory: PathBuf) -> io::Result<()> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).canonicalize()?;
    let resolved = directory.canonicalize()?;
    assert_eq!(resolved.file_name(), directory.file_name());
    assert_eq!(resolved.parent(), Some(root.as_path()));
    assert!(
        resolved
            .file_name()
            .and_then(|value| value.to_str())
            .is_some_and(|name| name.starts_with(PREFIX))
    );
    fs::remove_dir_all(resolved)
}
