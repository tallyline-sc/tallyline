// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Link counts for open recovery files on the storage worker.

use std::fs::File;
use std::io;

/// Reads the number of hard links to the open file without following another path.
///
/// # Errors
/// Returns an unavailable file identity or an unsupported operating system.
pub fn file_link_count(file: &File) -> io::Result<u64> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    {
        Ok(winapi_util::file::information(file)?.number_of_links())
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(file.metadata()?.nlink())
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"),
        target_os = "linux"
    )))]
    {
        let _ = file;
        Err(io::ErrorKind::Unsupported.into())
    }
}
