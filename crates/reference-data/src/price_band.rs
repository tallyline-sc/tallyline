// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Side-specific reference shared by recognition and reporting.

use crate::api::model::{PriceReferenceSource, PriorReference, ReferenceSnapshot};
use tallyline_shared_kernel::api::model::{
    CommodityId, PricePerScu, TerminalId, Timestamp, TradeSide,
};

impl ReferenceSnapshot {
    /// Selects the terminal reference first, falling back to the mapped commodity average.
    #[must_use]
    pub fn price_reference(
        &self,
        terminal: TerminalId,
        commodity: CommodityId,
        side: TradeSide,
    ) -> Option<PriceReference> {
        self.prior_reference(terminal, commodity, side)
            .map(PriceReference::terminal)
            .or_else(|| {
                self.commodity(commodity)?
                    .average_price(self.environment(), side)
                    .map(PriceReference::average)
            })
    }
}

/// A comparison price with its source and optional terminal time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceReference {
    value: PricePerScu,
    modified_at: Option<Timestamp>,
    source: PriceReferenceSource,
}
impl PriceReference {
    fn terminal(prior: PriorReference<'_>) -> Self {
        Self {
            value: prior.values().price,
            modified_at: Some(prior.modified_at()),
            source: PriceReferenceSource::Terminal,
        }
    }

    fn average(value: PricePerScu) -> Self {
        Self {
            value,
            modified_at: None,
            source: PriceReferenceSource::CommodityAverage,
        }
    }

    /// Returns the comparable price per SCU.
    #[must_use]
    pub const fn value(self) -> PricePerScu {
        self.value
    }

    /// Returns the observation time for a terminal price.
    #[must_use]
    pub const fn modified_at(self) -> Option<Timestamp> {
        self.modified_at
    }

    /// Returns the origin that determines the comparison band.
    #[must_use]
    pub const fn source(self) -> PriceReferenceSource {
        self.source
    }
}
