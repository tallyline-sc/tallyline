// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Original numeric readings on complete cards of a checked group.

use std::collections::HashMap;
use tallyline_recognition::api::model::{CardNumbers, FieldSource, NameDecision, StitchedScan};
use tallyline_shared_kernel::api::model::CaptureId;

/// A resolved commodity or a single name still awaiting identification.
#[derive(Debug, PartialEq)]
pub struct ObservedCommodity {
    name: NameDecision,
    cards: Vec<ObservedCard>,
}

impl ObservedCommodity {
    /// Returns the original decision without selecting an ambiguous candidate.
    #[must_use]
    pub const fn name(&self) -> &NameDecision {
        &self.name
    }

    /// Returns every contributing card in scroll and screen order.
    #[must_use]
    pub fn cards(&self) -> &[ObservedCard] {
        &self.cards
    }
}

/// One complete card with its source and unconfirmed detector readings.
#[derive(Debug, PartialEq)]
pub struct ObservedCard {
    source: FieldSource,
    page: usize,
    position: usize,
    numbers: CardNumbers,
}

impl ObservedCard {
    /// Returns the capture, its clock evidence and the original candidate index.
    #[must_use]
    pub const fn source(&self) -> FieldSource {
        self.source
    }

    /// Returns the one-based page in scroll order.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.page
    }

    /// Returns the one-based position among all complete cards on this page.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Returns the price and quantity without changing or confirming the Draft.
    #[must_use]
    pub const fn numbers(&self) -> &CardNumbers {
        &self.numbers
    }
}

pub(crate) fn collect<'a>(
    scan: &StitchedScan<'_>,
    numbers: impl Fn(CaptureId) -> Option<&'a [CardNumbers]>,
) -> Option<Vec<ObservedCommodity>> {
    let mut indexed = HashMap::new();
    for (page, capture) in scan.coverage().order().pages().iter().enumerate() {
        let id = capture.capture();
        for (index, fields) in numbers(id)?.iter().enumerate() {
            indexed.insert((id, fields.card_index), (page + 1, index + 1, fields));
        }
    }
    let mut observations = Vec::with_capacity(scan.rows().len());
    for row in scan.rows() {
        let mut cards = Vec::with_capacity(row.sources().len());
        for &source in row.sources() {
            let (page, position, fields) =
                indexed.remove(&(source.capture(), source.card_index()))?;
            cards.push(ObservedCard {
                source,
                page,
                position,
                numbers: fields.clone(),
            });
        }
        observations.push(ObservedCommodity {
            name: row.name().clone(),
            cards,
        });
    }
    Some(observations)
}
