// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Provenance of assessed field values on complete cards.

use crate::card_layout::{CaptureLayout, CompleteCard};
use crate::confidence::Confidence;
use tallyline_game::api::model::CaptureInstant;
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId};

/// Identifies one card in the original capture and preserves its clock reliability.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldSource {
    capture: CaptureId,
    card_index: usize,
    instant: CaptureInstant,
    pub(crate) clearance: f64,
    pub(crate) rounding: f64,
}

impl FieldSource {
    /// Returns the capture containing this field.
    #[must_use]
    pub const fn capture(self) -> CaptureId {
        self.capture
    }

    /// Returns the original candidate index before screen ordering.
    #[must_use]
    pub const fn card_index(self) -> usize {
        self.card_index
    }

    /// Returns the recording time with its certainty.
    #[must_use]
    pub const fn instant(self) -> CaptureInstant {
        self.instant
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CardPosition {
    pub(crate) index: usize,
    clearance: f64,
    rounding: f64,
}

impl CardPosition {
    pub(crate) fn source(self, capture: CaptureId, instant: CaptureInstant) -> FieldSource {
        FieldSource {
            capture,
            instant,
            card_index: self.index,
            clearance: self.clearance,
            rounding: self.rounding,
        }
    }
}

impl CaptureLayout {
    pub(crate) fn position(&self, card: &CompleteCard) -> CardPosition {
        let (clearance, rounding) = self.viewport.relative_clearance(card, self.dimensions[1]);
        CardPosition {
            index: card.index,
            clearance,
            rounding,
        }
    }

    /// Identifies a complete card in a separated layout by its original index.
    #[must_use]
    pub fn field_source(
        &self,
        card_index: usize,
        capture: CaptureId,
        instant: CaptureInstant,
    ) -> Option<FieldSource> {
        let card = self
            .separated_cards()
            .ok()?
            .iter()
            .find(|card| card.index == card_index)?;
        Some(self.position(card).source(capture, instant))
    }
}

/// One assessed value for a resolved commodity, before stitching.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardField<T> {
    source: FieldSource,
    commodity: CommodityId,
    value: T,
    confidence: Confidence,
}

impl<T> CardField<T> {
    /// Associates the original value and effective confidence with its source.
    #[must_use]
    pub const fn new(
        source: FieldSource,
        commodity: CommodityId,
        value: T,
        confidence: Confidence,
    ) -> Self {
        Self {
            source,
            commodity,
            value,
            confidence,
        }
    }

    /// Returns the card that supplied the reading.
    #[must_use]
    pub const fn source(&self) -> FieldSource {
        self.source
    }

    /// Returns the resolved commodity.
    #[must_use]
    pub const fn commodity(&self) -> CommodityId {
        self.commodity
    }

    /// Returns the original value.
    #[must_use]
    pub const fn value(&self) -> &T {
        &self.value
    }

    /// Returns the score after the capture and reader caps.
    #[must_use]
    pub const fn confidence(&self) -> Confidence {
        self.confidence
    }
}
