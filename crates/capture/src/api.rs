// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Capture time attribution and local calendar conversion.

pub mod model;

use model::LocalResolution;
use tallyline_shared_kernel::api::model::CivilTime;

/// Resolves a local calendar second using the system zone's rules on that date.
pub trait LocalTimeZone {
    /// Returns the possible instants for the supplied local time.
    fn resolve(&self, local: CivilTime) -> LocalResolution;
}
