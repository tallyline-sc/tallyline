// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unconfirmed terminal suggestions from a single masked selector.

use crate::panel_geometry::PreparedPanels;
use tallyline_reference_data::api::model::{
    LocationEvidence, NameSettings, ReferenceSnapshot, TerminalNames,
};
use tallyline_shared_kernel::api::model::{ImageRaster, TerminalId};

/// Terminal suggestions without the original inventory text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LocationHints {
    /// Possible terminals in canonical order, including uncertain neighbours.
    Candidates(Vec<TerminalId>),
    /// No usable match in the supplied catalogue.
    Unknown,
    /// The comparison exceeded its budget.
    LimitExceeded,
    /// The local reader could not process the field.
    Unavailable,
}

impl<Origin: Copy> PreparedPanels<Origin> {
    /// Reads only the prepared selector and treats every spelling as uncertain.
    #[must_use]
    pub fn location_hints(
        &self,
        snapshot: &ReferenceSnapshot,
        read: impl FnOnce(&ImageRaster) -> Option<String>,
    ) -> LocationHints {
        let Some(text) = read(self.location().raster()) else {
            return LocationHints::Unavailable;
        };
        match snapshot.terminal_name_matches(
            LocationEvidence::Uncertain(&text),
            NameSettings::default(),
            &[],
        ) {
            Ok(TerminalNames::Location(ids) | TerminalNames::Ambiguous(ids)) => {
                LocationHints::Candidates(ids)
            }
            Ok(
                TerminalNames::Unknown
                | TerminalNames::NoInventorySelected
                | TerminalNames::Refinery,
            ) => LocationHints::Unknown,
            Err(_) => LocationHints::LimitExceeded,
        }
    }
}
