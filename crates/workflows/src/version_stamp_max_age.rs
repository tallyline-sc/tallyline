// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Maximum age of a successful game version observation before an import.

use std::time::Duration;

/// A whole-minute freshness limit for dating newly imported captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VersionStampMaxAge(u8);

impl VersionStampMaxAge {
    /// Longest interval permitted between an observation and the import check.
    pub const MAX: Self = Self(30);

    /// Accepts zero through thirty minutes inclusive.
    #[must_use]
    pub const fn new(minutes: u8) -> Option<Self> {
        if minutes <= Self::MAX.0 {
            Some(Self(minutes))
        } else {
            None
        }
    }

    /// Returns the whole minutes stored in application preferences.
    #[must_use]
    pub const fn minutes(self) -> u8 {
        self.0
    }

    /// Returns the limit for the reference worker's elapsed-time check.
    #[must_use]
    pub fn duration(self) -> Duration {
        Duration::from_secs(u64::from(self.0) * 60)
    }
}

impl Default for VersionStampMaxAge {
    fn default() -> Self {
        Self::MAX
    }
}
