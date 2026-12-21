// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder identity without filesystem access.

use std::ffi::{OsStr, OsString};
use std::fmt::{self, Debug, Formatter};

/// Selected and resolved folder names, neither of which authorises opening files.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct FolderLocation {
    selected: OsString,
    resolved: OsString,
}

impl FolderLocation {
    /// Pairs the user's spelling with the adapter's resolution, rejecting empty names and NUL.
    #[must_use]
    pub fn from_resolved(selected: OsString, resolved: OsString) -> Option<Self> {
        if [&selected, &resolved]
            .into_iter()
            .any(|name| name.is_empty() || name.as_encoded_bytes().contains(&0))
        {
            return None;
        }
        Some(Self { selected, resolved })
    }

    /// Returns the original spelling for path checks and explicit display.
    #[must_use]
    pub fn as_os_str(&self) -> &OsStr {
        &self.selected
    }

    /// Returns the resolved name for duplicate and location-change checks.
    #[must_use]
    pub fn resolved(&self) -> &OsStr {
        &self.resolved
    }

    /// Identifies a repeated spelling or a second spelling of the same resolved folder.
    #[must_use]
    pub fn conflicts_with(&self, other: &Self) -> bool {
        self.selected == other.selected || self.resolved == other.resolved
    }
}

impl Debug for FolderLocation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("FolderLocation(<private>)")
    }
}
