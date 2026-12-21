// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! SQLite inspection of standalone files under the application writer lease.

use std::fmt::Write;
use std::io;
use std::path::Path;

/// Retains normal SQLite recovery semantics whenever a journal may hold newer pages.
pub(crate) fn standalone_uri(path: &Path) -> io::Result<Option<String>> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut sidecar = path.as_os_str().to_os_string();
        sidecar.push(suffix);
        match std::fs::symlink_metadata(&sidecar) {
            Ok(_) => return Ok(None),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }

    // SQLite can create WAL sidecars even on a read-only open.
    let absolute = std::path::absolute(path)?;
    let bytes = absolute.as_os_str().as_encoded_bytes();
    #[cfg(windows)]
    if !matches!(absolute.components().next(), Some(std::path::Component::Prefix(prefix))
        if matches!(prefix.kind(), std::path::Prefix::Disk(_)))
    {
        return Ok(None);
    }
    let mut uri = String::from(if cfg!(windows) { "file:/" } else { "file:" });
    for &byte in bytes {
        match byte {
            #[cfg(windows)]
            b'\\' => uri.push('/'),
            b'/' | b':' | b'.' | b'-' | b'_' | b'~' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => {
                uri.push(char::from(byte));
            }
            _ => write!(&mut uri, "%{byte:02X}").map_err(io::Error::other)?,
        }
    }
    uri.push_str("?immutable=1");
    Ok(Some(uri))
}
