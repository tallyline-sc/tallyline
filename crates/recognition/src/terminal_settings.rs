// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The most permissive supported thresholds for terminal resolution.

use crate::card_layout::CARD_LIMIT;
use std::num::NonZeroU32;
use tallyline_reference_data::api::model::NameSettings;

pub(crate) const FULL_PERCENT: usize = 100;

/// A card count or containment margin outside the supported range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidTerminalSettings;

/// Assortment thresholds for automatic location selection.
pub struct TerminalResolutionSettings {
    /// The same spelling thresholds as the global commodity pass.
    pub(crate) names: NameSettings,
    pub(crate) minimum: usize,
    pub(crate) margin_percent: usize,
    pub(crate) staleness: Option<NonZeroU32>,
}

impl Default for TerminalResolutionSettings {
    fn default() -> Self {
        Self {
            names: NameSettings::default(),
            minimum: 3,
            margin_percent: 25,
            staleness: None,
        }
    }
}

impl TerminalResolutionSettings {
    /// Tightens the minimum distinct card count and separation in percentage points.
    ///
    /// # Errors
    /// Requires 3 to 128 distinct goods and a margin of 25 to 100 percent.
    pub fn new(minimum: usize, margin_percent: usize) -> Result<Self, InvalidTerminalSettings> {
        let defaults = Self::default();
        if !(defaults.minimum..=CARD_LIMIT).contains(&minimum)
            || !(defaults.margin_percent..=FULL_PERCENT).contains(&margin_percent)
        {
            return Err(InvalidTerminalSettings);
        }
        Ok(Self {
            minimum,
            margin_percent,
            ..defaults
        })
    }

    /// Sets the same spelling thresholds as the global commodity pass.
    #[must_use]
    pub const fn with_names(mut self, names: NameSettings) -> Self {
        self.names = names;
        self
    }

    /// Requests a freshness window in days subject to the snapshot's constraints.
    #[must_use]
    pub const fn with_staleness(mut self, days: Option<NonZeroU32>) -> Self {
        self.staleness = days;
        self
    }
}
