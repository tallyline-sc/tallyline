// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Free space policy for masked OCR working copies.

/// Minimum available space after publishing a panel pair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelReserve {
    /// 64 MiB leaves room for ten measured 95th-percentile pairs.
    #[default]
    Mib64,
    /// 128 MiB.
    Mib128,
    /// 256 MiB.
    Mib256,
    /// 512 MiB.
    Mib512,
}

impl PanelReserve {
    /// Supported settings in ascending order.
    pub const ALL: [Self; 4] = [Self::Mib64, Self::Mib128, Self::Mib256, Self::Mib512];

    /// Returns the whole number of mebibytes stored in settings.
    #[must_use]
    pub const fn mib(self) -> u16 {
        match self {
            Self::Mib64 => 64,
            Self::Mib128 => 128,
            Self::Mib256 => 256,
            Self::Mib512 => 512,
        }
    }

    /// Returns the minimum number of available bytes after a write.
    #[must_use]
    pub fn bytes(self) -> u64 {
        const MIB: u64 = 1024 * 1024;
        u64::from(self.mib()) * MIB
    }
}

/// Space remaining after a proposed write, without retaining drive measurements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelSpace {
    /// The proposed write leaves the reserve intact.
    Ready,
    /// The write would use part of the reserve or exceed available space.
    Low,
    /// Available space could not be established.
    Unknown,
}

impl PanelSpace {
    /// Assesses a proposed size in bytes. Use zero for a reserve-only check.
    #[must_use]
    pub fn for_write(available: Option<u64>, reserve: u64, size: u64) -> Self {
        match available {
            None => Self::Unknown,
            Some(free) if free.checked_sub(size).is_some_and(|left| left >= reserve) => Self::Ready,
            Some(_) => Self::Low,
        }
    }
}
