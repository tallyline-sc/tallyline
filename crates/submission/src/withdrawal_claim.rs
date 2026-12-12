// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact immutable authority for one independently identified withdrawal operation.

use crate::api::model::{
    InvalidSubmission, JobId, PayloadHash, RowEditability, SubmissionJob, SubmissionLifecycle,
    SubmissionRequest, UexReportStatus, VerifiedUexReport,
};
use tallyline_shared_kernel::api::model::{RowId, Timestamp};

/// A single displayed row and the evidence versions reviewed by the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WithdrawalSelection {
    /// Immutable released row within the selected job.
    pub row: RowId,
    /// Revision of the displayed editability evidence.
    pub lifecycle_revision: u64,
    /// Displayed operation history revision, absent before the first claim.
    pub withdrawal_revision: Option<u64>,
}

/// An operation identity within one immutable submission origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WithdrawalOperationId(u64);
impl WithdrawalOperationId {
    /// Validates a nonzero operation identity.
    #[must_use]
    pub const fn new(value: u64) -> Option<Self> {
        if value == 0 { None } else { Some(Self(value)) }
    }
    /// Returns the durable operation number.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Persisted intent fields reconstructed against exact retained production proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredWithdrawalIntent {
    /// Independent operation number.
    pub operation: u64,
    /// Exact released row.
    pub row: RowId,
    /// Durable admission time.
    pub admitted_at: Timestamp,
    /// Original committed editable observation time.
    pub checked_at: Timestamp,
}

/// One exact row operation whose completion is independent of polling revisions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WithdrawalClaim {
    operation: WithdrawalOperationId,
    job: JobId,
    request: SubmissionRequest,
    attempt: usize,
    started_at: Timestamp,
    ended_at: Timestamp,
    payload_hash: PayloadHash,
    date_added: Timestamp,
    receipt: VerifiedUexReport,
    admitted_at: Timestamp,
    checked_at: Timestamp,
}
impl WithdrawalClaim {
    /// Admits only an exact row with a committed editable observation.
    ///
    /// # Errors
    /// Refuses stale, absent or noneditable row evidence.
    pub fn try_new(
        operation: u64,
        source: &SubmissionLifecycle,
        row: RowId,
        at: Timestamp,
    ) -> Result<Self, InvalidSubmission> {
        let observation = source.observation(row).ok_or(InvalidSubmission)?;
        if observation.status() == UexReportStatus::Consolidated
            || observation.editability() != RowEditability::Editable
            || observation.checked_at() > at
        {
            return Err(InvalidSubmission);
        }
        Self::restore(
            source,
            &StoredWithdrawalIntent {
                operation,
                row,
                admitted_at: at,
                checked_at: observation.checked_at(),
            },
        )
    }
    pub(crate) fn restore(
        source: &SubmissionLifecycle,
        stored: &StoredWithdrawalIntent,
    ) -> Result<Self, InvalidSubmission> {
        let job = source.source();
        let attempt = job.attempts().last().ok_or(InvalidSubmission)?;
        let receipt = source
            .receipts()
            .iter()
            .find(|receipt| receipt.row() == stored.row)
            .ok_or(InvalidSubmission)?;
        if stored.checked_at > stored.admitted_at
            || !receipt.matches_at(job.request(), attempt.date_added())
        {
            return Err(InvalidSubmission);
        }
        Ok(Self {
            operation: WithdrawalOperationId::new(stored.operation).ok_or(InvalidSubmission)?,
            job: job.id(),
            request: job.request().clone(),
            attempt: job.attempts().len(),
            started_at: attempt.started_at(),
            ended_at: attempt.ended_at().ok_or(InvalidSubmission)?,
            payload_hash: attempt.payload_hash(),
            date_added: attempt.date_added(),
            receipt: receipt.clone(),
            admitted_at: stored.admitted_at,
            checked_at: stored.checked_at,
        })
    }
    /// Returns the independent operation identity.
    #[must_use]
    pub const fn operation(&self) -> WithdrawalOperationId {
        self.operation
    }
    /// Returns the immutable owning job.
    #[must_use]
    pub const fn job(&self) -> JobId {
        self.job
    }
    /// Returns the selected local row.
    #[must_use]
    pub const fn row(&self) -> RowId {
        self.receipt.row()
    }
    /// Borrows the exact verified remote identity.
    #[must_use]
    pub const fn receipt(&self) -> &VerifiedUexReport {
        &self.receipt
    }
    /// Borrows the original released request.
    #[must_use]
    pub const fn request(&self) -> &SubmissionRequest {
        &self.request
    }
    /// Returns durable admission time.
    #[must_use]
    pub const fn admitted_at(&self) -> Timestamp {
        self.admitted_at
    }
    /// Returns the original editable observation time.
    #[must_use]
    pub const fn checked_at(&self) -> Timestamp {
        self.checked_at
    }
    /// Preserves exact request and attempt identity through append-only receipt growth.
    #[must_use]
    pub fn matches_job(&self, job: &SubmissionJob) -> bool {
        job.id() == self.job
            && job.request() == &self.request
            && job.attempts().len() == self.attempt
            && job.attempts().last().is_some_and(|attempt| {
                attempt.started_at() == self.started_at
                    && attempt.ended_at() == Some(self.ended_at)
                    && attempt.payload_hash() == self.payload_hash
                    && attempt.date_added() == self.date_added
            })
            && self.receipt.matches_at(job.request(), self.date_added)
    }
    /// Returns validated persistence fields without mutable ledger versions.
    #[must_use]
    pub fn stored(&self) -> StoredWithdrawalIntent {
        StoredWithdrawalIntent {
            operation: self.operation.get(),
            row: self.row(),
            admitted_at: self.admitted_at,
            checked_at: self.checked_at,
        }
    }
}
