// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Review of optional container sizes across the complete cards of a commodity.

use crate::card_field::FieldSource;
use crate::cargo_observation::{CargoFinding, CargoObservation};
use crate::commodity_rows::CommodityRow;
use crate::confidence::{Confidence, SendThreshold};
use crate::stitching::{StitchError, StitchedField};
use tallyline_reference_data::api::model::{ReferenceSnapshot, Terminal, UexEnvironment};
use tallyline_shared_kernel::api::model::{ContainerSize, TerminalId};

/// Original size lists with independent findings for each card.
#[derive(Debug)]
pub struct CargoAssessment {
    field: Option<StitchedField<Vec<ContainerSize>>>,
    findings: Vec<(FieldSource, CargoFinding)>,
    threshold: SendThreshold,
    unreadable: Option<Confidence>,
}

impl CargoAssessment {
    /// Returns all parsed lists and their combined confidence, if any were legible.
    #[must_use]
    pub const fn field(&self) -> Option<&StitchedField<Vec<ContainerSize>>> {
        self.field.as_ref()
    }

    /// Returns the reasons for review in source order.
    #[must_use]
    pub fn findings(&self) -> &[(FieldSource, CargoFinding)] {
        &self.findings
    }

    /// Combines the legible evidence with the lowest score of any unreadable card.
    #[must_use]
    pub fn confidence(&self) -> Option<Confidence> {
        self.field()
            .map(StitchedField::confidence)
            .into_iter()
            .chain(self.unreadable)
            .reduce(Confidence::lower)
    }

    /// Returns sizes that pass this field's checks without manual confirmation.
    #[must_use]
    pub fn eligible_sizes(&self) -> Option<&[ContainerSize]> {
        let field = self.field()?;
        if !self.findings.is_empty() || !self.threshold.permits(field.confidence()) {
            return None;
        }
        field.proposal().map(Vec::as_slice)
    }
}

/// Container checks for a terminal in the capture's reference snapshot.
pub struct CargoCheck<'a> {
    terminal: &'a Terminal,
}

impl<'reference> CargoCheck<'reference> {
    /// Binds the size limit to a selectable terminal of the mapped environment.
    #[must_use]
    pub fn for_terminal(
        snapshot: &'reference ReferenceSnapshot,
        environment: UexEnvironment,
        terminal: TerminalId,
    ) -> Option<Self> {
        if snapshot.environment() != environment {
            return None;
        }
        Some(Self {
            terminal: snapshot.terminal(terminal)?,
        })
    }

    /// Compares the size evidence on each complete card, skipping absent rows.
    ///
    /// # Errors
    /// Returns the field comparison error for unresolved or repeated sources.
    pub fn assess<'a>(
        &self,
        row: &CommodityRow<'_>,
        threshold: SendThreshold,
        mut read: impl FnMut(FieldSource) -> Option<CargoObservation<'a>>,
    ) -> Result<CargoAssessment, StitchError> {
        let mut findings = Vec::new();
        let mut unreadable = None;
        let comparison = row.compare_field(threshold, |source| {
            let observation = read(source)?;
            match observation.evaluate(self.terminal, |reason| findings.push((source, reason))) {
                Ok(value) => Some(value),
                Err(score) => {
                    findings.push((source, CargoFinding::Unreadable));
                    unreadable = Some(unreadable.map_or(score, |prior| score.lower(prior)));
                    None
                }
            }
        });
        let field = match comparison {
            Ok(field) => Some(field),
            Err(StitchError::Empty) => None,
            Err(error) => return Err(error),
        };
        Ok(CargoAssessment {
            field,
            findings,
            threshold,
            unreadable,
        })
    }
}
