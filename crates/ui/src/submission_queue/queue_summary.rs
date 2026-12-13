// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive summary of outstanding queue decisions and the earliest cooldown.

use super::SubmissionQueue;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{
    JobPhase, SendHoldReason, SubmissionHoldReason, SubmissionJob, SubmissionPauseReason,
    SubmissionResult, SubmissionRetrySettings, SubmissionServiceCause, SubmissionWaitReason,
};

#[derive(Clone, Copy, Default)]
pub(crate) struct QueueSummary {
    pub(super) sending: bool,
    pub(crate) held: usize,
    pub(crate) review: usize,
    pub(crate) cooldown: Option<Timestamp>,
}

impl SubmissionQueue {
    pub(crate) fn service_blocked(&self, cause: SubmissionServiceCause) -> bool {
        self.service_fences
            .iter()
            .any(|fence| fence.cause() == cause)
            || (cause == SubmissionServiceCause::DailyQuota
                && !self.authenticated_quotas.is_empty())
    }

    pub(crate) fn summary(&self) -> QueueSummary {
        let mut summary = self.job_summary;
        for wait in &self.waiting {
            match wait.reason {
                SubmissionWaitReason::CooldownUntil(until) => summary.include_cooldown(until),
                SubmissionWaitReason::AccountChanged
                | SubmissionWaitReason::AccountUnavailable
                | SubmissionWaitReason::Context(
                    SendHoldReason::AccountChanged | SendHoldReason::AccountUnavailable,
                )
                | SubmissionWaitReason::NewerObservationReview => summary.review += 1,
                SubmissionWaitReason::InFlight
                | SubmissionWaitReason::EarlierObservationPending
                | SubmissionWaitReason::UnresolvedNewerObservation
                | SubmissionWaitReason::Context(
                    SendHoldReason::AcceptanceClosed | SendHoldReason::ReferenceUnavailable,
                )
                | SubmissionWaitReason::RowBudget
                | SubmissionWaitReason::Unavailable => continue,
            }
        }
        summary
    }
}

impl QueueSummary {
    pub(super) fn from_jobs(jobs: &[SubmissionJob]) -> Self {
        let mut summary = Self::default();
        let retry = SubmissionRetrySettings::default();
        for job in jobs {
            summary.sending |= job.phase() == JobPhase::Sending;
            let automatic_retry = retry.automatic_retry_at(job, jobs);
            if job.phase() == JobPhase::Held {
                summary.held += 1;
                if matches!(
                    job.result(),
                    Some(SubmissionResult::Held(SubmissionHoldReason::Cooldown))
                ) && let Some(until) = automatic_retry
                {
                    summary.include_cooldown(until);
                }
            }
            if needs_review(job, &retry, automatic_retry) {
                summary.review += 1;
            }
        }
        summary
    }

    fn include_cooldown(&mut self, until: Timestamp) {
        self.cooldown = Some(self.cooldown.map_or(until, |current| current.min(until)));
    }
}

pub(super) fn quota_attempts_exhausted(
    job: &SubmissionJob,
    retry: &SubmissionRetrySettings,
) -> bool {
    job.phase() == JobPhase::Held
        && job.result().is_some_and(SubmissionResult::is_daily_quota)
        && job.attempts().len() >= retry.maximum_attempts()
}

pub(super) fn uncertain_delivery(job: &SubmissionJob) -> bool {
    job.phase() == JobPhase::OutcomeUnknown
        && job.unknown_decision().is_none()
        && job.verified_row_receipts().count() < job.request().rows().len()
}

fn needs_review(
    job: &SubmissionJob,
    retry: &SubmissionRetrySettings,
    automatic_retry: Option<Timestamp>,
) -> bool {
    if job.can_acknowledge_service_pause() {
        return true;
    }
    match job.phase() {
        JobPhase::Held => {
            quota_attempts_exhausted(job, retry) || (job.can_retry() && automatic_retry.is_none())
        }
        JobPhase::Paused => {
            job.can_retry()
                || job.result().and_then(SubmissionResult::account_pause)
                    == Some(SubmissionPauseReason::UpdateRequired)
        }
        JobPhase::OutcomeUnknown => uncertain_delivery(job),
        JobPhase::PartiallyAccepted => job
            .request()
            .rows()
            .iter()
            .any(|row| job.can_decide_row(row.id())),
        JobPhase::Queued
        | JobPhase::Sending
        | JobPhase::Succeeded
        | JobPhase::Returned
        | JobPhase::Cancelled
        | JobPhase::Rejected => false,
    }
}
