// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Repository-independent numeric review with one explicit policy and assessment time.

use crate::api::model::{ManualReview, Report, ReportKey, StockSettings};
use crate::api::{DeviationAssessor, RepositoryError};
use tallyline_game::api::model::EnvironmentMapping;
use tallyline_reference_data::api::model::{ReferenceSnapshot, ScuTolerance};
use tallyline_shared_kernel::api::model::{Percent, Timestamp};

/// Immutable review policy shared by Draft editing and atomic release/send workflows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManualReviewer {
    mapping: EnvironmentMapping,
    stock_settings: StockSettings,
    price_tolerance_override: Option<Percent>,
}
impl ManualReviewer {
    /// Captures validated stock settings, current channel mapping and the optional price tightening.
    #[must_use]
    pub const fn new(
        mapping: EnvironmentMapping,
        stock_settings: StockSettings,
        price_tolerance_override: Option<Percent>,
    ) -> Self {
        Self {
            mapping,
            stock_settings,
            price_tolerance_override,
        }
    }
    /// Reassesses this exact Report without repository access, using one explicit assessment time.
    ///
    /// # Errors
    /// Refuses mismatched context and unavailable exact arithmetic without changing source values.
    pub fn reassess(
        &self,
        report: Report,
        snapshot: &ReferenceSnapshot,
        now: Timestamp,
    ) -> Result<ManualReview, RepositoryError> {
        let assessor = self.deviations(report.key(), snapshot, now)?;
        let prices = assessor.prices(report.rows());
        if prices
            .iter()
            .any(|assessment| assessment.unavailable().is_some())
        {
            return Err(RepositoryError::AssessmentUnavailable);
        }
        let stocks = assessor.stocks(report.rows());
        if stocks
            .iter()
            .any(|assessment| assessment.unavailable().is_some())
        {
            return Err(RepositoryError::AssessmentUnavailable);
        }
        let statuses = assessor.statuses(report.rows());
        let next = report
            .reassess_prices(&prices, snapshot.environment())
            .and_then(|report| report.reassess_stocks(&stocks, snapshot.environment()))
            .and_then(|report| report.reassess_status(&statuses, snapshot.environment()))
            .map_err(|_| RepositoryError::Invalid)?;
        let accepted_references = next
            .rows()
            .iter()
            .filter_map(|row| match assessor.prior(row) {
                Some(tallyline_reference_data::api::model::PriorReference::AcceptedLocal(
                    prior,
                )) => Some(crate::manual_review::AcceptedReference {
                    row: row.id(),
                    prior: prior.clone(),
                }),
                _ => None,
            })
            .collect();
        Ok(ManualReview::new(
            next,
            self.stock_settings,
            prices,
            stocks,
            statuses,
            accepted_references,
        ))
    }
    /// Resolves a channel with the exact immutable mapping used for this review policy.
    #[must_use]
    pub fn environment_for(
        &self,
        channel: tallyline_game::api::model::GameEnvironment,
    ) -> tallyline_reference_data::api::model::UexEnvironment {
        self.mapping.environment(channel)
    }
    /// Binds observed and user-entered values to the same reference policy.
    ///
    /// # Errors
    /// Refuses a snapshot from a different mapped environment.
    pub fn deviations<'a>(
        &self,
        key: ReportKey,
        snapshot: &'a ReferenceSnapshot,
        now: Timestamp,
    ) -> Result<DeviationAssessor<'a>, RepositoryError> {
        self.with_stock_tolerance(key, snapshot, now, self.stock_settings.tolerance())
    }

    pub(crate) fn with_stock_tolerance<'a>(
        &self,
        key: ReportKey,
        snapshot: &'a ReferenceSnapshot,
        now: Timestamp,
        stock_tolerance: ScuTolerance,
    ) -> Result<DeviationAssessor<'a>, RepositoryError> {
        if self.environment_for(key.environment()) != snapshot.environment() {
            return Err(RepositoryError::Invalid);
        }
        Ok(DeviationAssessor::new(
            key,
            snapshot,
            now,
            self.price_tolerance_override,
            stock_tolerance,
        ))
    }
}
