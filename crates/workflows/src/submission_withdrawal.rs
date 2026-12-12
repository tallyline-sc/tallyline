// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atomic independent withdrawal operations and exact accepted-prior arbitration.

use std::collections::BTreeMap;
use tallyline_reference_data::api::model::{
    AcceptedLocalPrior, AcceptedPriorHistory, InvalidPrior, LocalPriorProjection,
    LocalPriorRevocation,
};
use tallyline_shared_kernel::api::model::{RowId, Timestamp};
use tallyline_submission::api::model::{
    CompletedWithdrawal, JobId, SubmissionJob, SubmissionLifecycle, SubmissionRepositoryError,
    SubmissionServiceFence, SubmissionWithdrawal, TokenAdmission, WithdrawalClaim,
    WithdrawalClearance, WithdrawalRecovery, WithdrawalSelection,
};

/// Owns durable row mutation intent and all same-database completion projections.
pub trait SubmissionWithdrawalStore {
    /// Loads validated operation history independently of original delivery history.
    ///
    /// # Errors
    /// Refuses corrupt source proof or unavailable storage.
    fn load_withdrawal(
        &mut self,
        job: JobId,
    ) -> Result<Option<SubmissionWithdrawal>, SubmissionRepositoryError>;
    /// Claims a removal without evidence to distinguish tokens under a service hold.
    ///
    /// # Errors
    /// Refuses stale versions, noneditable proof and duplicate operation admission.
    fn claim_withdrawal(
        &mut self,
        job: &SubmissionJob,
        selection: WithdrawalSelection,
        at: Timestamp,
    ) -> Result<WithdrawalClaim, SubmissionRepositoryError> {
        self.claim_withdrawal_with_admission(job, selection, at, &TokenAdmission::default())
            .map(|(_, claim)| claim)
    }

    /// Commits one row intent after checking durable service blocks for the selected token.
    ///
    /// # Errors
    /// Refuses active blocks, stale versions, noneditable proof and duplicate operations.
    fn claim_withdrawal_with_admission(
        &mut self,
        job: &SubmissionJob,
        selection: WithdrawalSelection,
        at: Timestamp,
        admission: &TokenAdmission,
    ) -> Result<(SubmissionWithdrawal, WithdrawalClaim), SubmissionRepositoryError>;
    /// Atomically persists sealed result, Report, prior, clearance and outbox.
    ///
    /// # Errors
    /// Refuses conflicting operation identity or failed atomic persistence without losing evidence.
    fn commit_withdrawal(
        &mut self,
        completed: &CompletedWithdrawal,
    ) -> Result<SubmissionWithdrawal, SubmissionRepositoryError>;
    /// Records one read or acknowledgement against an exact removal hold.
    ///
    /// # Errors
    /// Refuses stale, unverified or unrelated recovery evidence and failed local commits.
    fn recover_withdrawal(
        &mut self,
        fence: SubmissionServiceFence,
        recovery: WithdrawalRecovery,
    ) -> Result<SubmissionWithdrawal, SubmissionRepositoryError>;

    /// Reads successful exact-origin clearance without changing retained attempts or budgets.
    ///
    /// # Errors
    /// Refuses unavailable or inconsistent proof rather than assuming cleared history.
    fn withdrawal_clearances(
        &mut self,
    ) -> Result<Vec<WithdrawalClearance>, SubmissionRepositoryError>;
    /// Closes interrupted claims as uncertain without dispatching another mutation.
    ///
    /// # Errors
    /// Refuses failed atomic recovery without publishing state.
    fn recover_withdrawals(
        &mut self,
        at: Timestamp,
    ) -> Result<BTreeMap<JobId, SubmissionWithdrawal>, SubmissionRepositoryError>;
}

pub(crate) fn revoke_exact_prior(
    history: &AcceptedPriorHistory,
    expected: &AcceptedLocalPrior,
    reason: LocalPriorRevocation,
) -> Result<AcceptedPriorHistory, InvalidPrior> {
    let record = history
        .records()
        .iter()
        .find(|record| {
            record.prior().context().submission == expected.context().submission
                && record.prior().commodity() == expected.commodity()
        })
        .ok_or(InvalidPrior)?;
    if record.prior() != expected {
        return Err(InvalidPrior);
    }
    match record.projection() {
        LocalPriorProjection::Active => {
            history.revoked(expected.context().submission, expected.commodity(), reason)
        }
        LocalPriorProjection::Refreshed | LocalPriorProjection::Revoked(_) => Ok(history.clone()),
    }
}
/// Revokes an exact accepted row while preserving an earlier final projection.
///
/// # Errors
/// Refuses missing or inconsistent original accepted values and provenance.
pub fn withdrawal_prior_history(
    source: &SubmissionLifecycle,
    history: &AcceptedPriorHistory,
    row: RowId,
) -> Result<AcceptedPriorHistory, InvalidPrior> {
    let commodity = source
        .source()
        .request()
        .rows()
        .iter()
        .find(|candidate| candidate.id() == row)
        .ok_or(InvalidPrior)?
        .commodity();
    let expected = crate::submission_priors::accepted_submission_priors(source.source())?;
    let prior = expected
        .iter()
        .find(|prior| prior.commodity() == commodity)
        .ok_or(InvalidPrior)?;
    revoke_exact_prior(history, prior, LocalPriorRevocation::Withdrawn)
}
/// Returns accepted rows in release order once every row has a known outcome.
#[must_use]
pub fn complete_withdrawal_rows(job: &SubmissionJob) -> Option<Vec<RowId>> {
    let mut accepted = Vec::new();
    for row in job.request().rows() {
        let result = job.row_result(row.id())?;
        if result.is_accepted() {
            accepted.push(row.id());
        } else if !result.is_not_accepted() {
            return None;
        }
    }
    (!accepted.is_empty()).then_some(accepted)
}
