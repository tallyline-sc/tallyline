// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lossless platform names confined to the local file register.

use crate::api::StorageError;
use std::path::{Path, PathBuf};

fn validate(path: &Path) -> Result<(), StorageError> {
    if path.is_absolute() && !path.as_os_str().as_encoded_bytes().contains(&0) {
        Ok(())
    } else {
        Err(StorageError::InvalidCache)
    }
}

pub(super) fn encode(path: &Path) -> Result<Vec<u8>, StorageError> {
    validate(path)?;
    Ok(native::encode(path))
}

pub(super) fn decode(bytes: &[u8]) -> Result<PathBuf, StorageError> {
    let path = native::decode(bytes).ok_or(StorageError::InvalidCache)?;
    validate(&path)?;
    Ok(path)
}

#[cfg(windows)]
mod native {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};

    const WINDOWS: u8 = b'W';

    pub(super) fn encode(path: &Path) -> Vec<u8> {
        std::iter::once(WINDOWS)
            .chain(path.as_os_str().encode_wide().flat_map(u16::to_le_bytes))
            .collect()
    }

    pub(super) fn decode(bytes: &[u8]) -> Option<PathBuf> {
        let (units, tail) = bytes.strip_prefix(&[WINDOWS])?.as_chunks::<2>();
        if !tail.is_empty() {
            return None;
        }
        let wide: Vec<_> = units.iter().copied().map(u16::from_le_bytes).collect();
        Some(PathBuf::from(OsString::from_wide(&wide)))
    }
}

#[cfg(unix)]
mod native {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    const UNIX: u8 = b'U';

    pub(super) fn encode(path: &Path) -> Vec<u8> {
        let bytes = path.as_os_str().as_bytes();
        let mut encoded = Vec::with_capacity(bytes.len() + 1);
        encoded.push(UNIX);
        encoded.extend_from_slice(bytes);
        encoded
    }

    pub(super) fn decode(bytes: &[u8]) -> Option<PathBuf> {
        Some(PathBuf::from(OsStr::from_bytes(
            bytes.strip_prefix(&[UNIX])?,
        )))
    }
}
