// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only association of size evidence with one editable Draft.

use crate::api::DeviationAssessor;
use crate::api::model::{CargoDeviation, Report, ReportRow};
use std::collections::HashMap;
use tallyline_recognition::api::CargoCheck;
use tallyline_recognition::api::model::{
    CargoAssessment, CargoObservation, CommodityRow, FieldSource, NameDecision, SendThreshold,
    StitchError, StitchedScan,
};
use tallyline_shared_kernel::api::model::RowId;

/// A proposed size reading could not be attributed to an editable row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CargoRefusal {
    /// Either the report or its scan membership is closed.
    NotDraft,
    /// The report, key, time evidence or source identities disagree.
    WrongGroup,
    /// The chosen terminal is unavailable in the mapped environment.
    Unavailable,
    /// The requested row lacks a matching uniquely resolved commodity.
    NoMatchingRow,
    /// The card evidence cannot be stitched unambiguously to this commodity.
    InvalidSources(StitchError),
}

/// An optional size proposal and its independent comparison for this Draft row.
#[derive(Debug)]
pub struct CargoRowReview<'reference> {
    reading: CargoAssessment,
    deviation: Option<CargoDeviation<'reference>>,
}

impl<'reference> CargoRowReview<'reference> {
    /// Returns original size readings, including withheld alternatives.
    #[must_use]
    pub const fn reading(&self) -> &CargoAssessment {
        &self.reading
    }

    /// Returns a comparison only for a set eligible for inclusion.
    #[must_use]
    pub const fn deviation(&self) -> Option<CargoDeviation<'reference>> {
        self.deviation
    }
}

/// A checked association between a Draft, its complete card sources and a snapshot.
pub struct CargoReview<'a, 'reference> {
    assessor: &'a DeviationAssessor<'reference>,
    rows: HashMap<RowId, (&'a ReportRow, &'a CommodityRow<'a>)>,
    check: CargoCheck<'reference>,
}

impl<'a, 'reference> CargoReview<'a, 'reference> {
    pub(crate) fn new(
        assessor: &'a DeviationAssessor<'reference>,
        draft: &'a Report,
        stitched: &'a StitchedScan<'a>,
        check: CargoCheck<'reference>,
    ) -> Self {
        let by_good: HashMap<_, _> = draft
            .rows()
            .iter()
            .map(|row| (row.commodity(), row))
            .collect();
        let rows = stitched
            .rows()
            .iter()
            .filter_map(|commodity| {
                let NameDecision::Unique(id) = commodity.name() else {
                    return None;
                };
                let &row = by_good.get(id)?;
                Some((row.id(), (row, commodity)))
            })
            .collect();
        Self {
            assessor,
            rows,
            check,
        }
    }

    /// Assesses optional sizes from complete matching cards without editing the Draft.
    ///
    /// # Errors
    /// Refuses missing row identities, unresolved commodities and conflicting source identities.
    pub fn row<'text>(
        &self,
        id: RowId,
        threshold: SendThreshold,
        read: impl FnMut(FieldSource) -> Option<CargoObservation<'text>>,
    ) -> Result<CargoRowReview<'reference>, CargoRefusal> {
        let &(row, commodity) = self.rows.get(&id).ok_or(CargoRefusal::NoMatchingRow)?;
        let reading = self
            .check
            .assess(commodity, threshold, read)
            .map_err(CargoRefusal::InvalidSources)?;
        let deviation = self.assessor.cargo(row, reading.eligible_sizes());
        Ok(CargoRowReview { reading, deviation })
    }
}
