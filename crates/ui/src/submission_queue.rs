// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Committed submission history and version-bound queue actions.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::resolution_queue_action::ResolutionQueueAction;
use tallyline_shared_kernel::api::model::SubmissionMode;
use tallyline_submission::api::model::{
    CooldownPartition, JobId, JobPhase, SubmissionApplicationError, SubmissionJob,
    SubmissionRepositoryError, SubmissionResult, VerifiedReceiptMapping, VerifiedUexReport,
};
use tallyline_submission::api::model::{
    NotProcessed, SendReturnReason, SubmissionAccountCheck, SubmissionCorrection,
    SubmissionHoldReason, SubmissionPauseReason, SubmissionRetrySettings, SubmissionReturnReason,
    SubmissionServiceCause, SubmissionServiceFence, SubmissionWait,
};

/// An explicit queue action without credentials or mutable report values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueCommand {
    /// Acknowledges one service hold without issuing a new withdrawal.
    AcknowledgeWithdrawal {
        /// Exact removal and its committed history revision.
        fence: SubmissionServiceFence,
        /// Displayed source revision.
        expected_revision: u64,
        /// Reviewed validation session.
        session: u64,
    },
    /// Withdraws one exact editable row using the displayed validation session.
    Withdraw {
        /// Stable original job identity.
        id: JobId,
        /// Committed source revision shown before activation.
        expected_revision: u64,
        /// Displayed lifecycle and withdrawal evidence for this row.
        selection: tallyline_submission::api::model::WithdrawalSelection,
        /// Non-secret revision of the validated account and token binding.
        session: u64,
    },
    /// Refreshes lifecycle evidence for the exact displayed source and ledger.
    RefreshLifecycle {
        /// Stable original job identity.
        id: JobId,
        /// Committed source revision displayed before the action.
        expected_revision: u64,
        /// Committed lifecycle revision, absent before its first admission.
        expected_lifecycle: Option<u64>,
    },
    /// Explicitly partitions the exact displayed queued revision into two releases.
    Split {
        /// Stable original job identity.
        id: JobId,
        /// Committed revision displayed before the action.
        expected_revision: u64,
        /// Reviewed validation session.
        session: u64,
        /// Reviewed row groups and deadlines.
        preview: CooldownPartition,
    },
    /// Resolves only the exact partial or unknown origin explicitly inspected by the user.
    Resolve {
        /// Stable local submission identity.
        id: JobId,
        /// The committed version displayed before the action.
        expected_revision: u64,
        /// The explicit action without transport authority.
        action: ResolutionQueueAction,
    },
    /// Retries only the eligible exact version explicitly shown to the user.
    Retry {
        /// Stable local submission identity.
        id: JobId,
        /// The committed version observed before the action.
        expected_revision: u64,
    },
    /// Cancels only the exact unsent job version shown to the user.
    Cancel {
        /// Stable local submission identity.
        id: JobId,
        /// The committed version observed before the action.
        expected_revision: u64,
    },
}

impl QueueCommand {
    fn identity(&self) -> (JobId, u64) {
        match *self {
            Self::AcknowledgeWithdrawal {
                fence,
                expected_revision,
                ..
            } => (fence.source(), expected_revision),
            Self::Withdraw {
                id,
                expected_revision,
                ..
            }
            | Self::RefreshLifecycle {
                id,
                expected_revision,
                ..
            }
            | Self::Resolve {
                id,
                expected_revision,
                ..
            }
            | Self::Split {
                id,
                expected_revision,
                ..
            }
            | Self::Cancel {
                id,
                expected_revision,
            }
            | Self::Retry {
                id,
                expected_revision,
            } => (id, expected_revision),
        }
    }
}

/// Current committed job views and one outstanding explicit cancellation.
#[derive(Default)]
pub struct SubmissionQueue {
    client_version: Option<tallyline_shared_kernel::api::model::ReleaseVersion>,
    service_fences: Vec<SubmissionServiceFence>,
    authenticated_quotas: Vec<tallyline_submission::api::model::TokenQuotaObservation>,
    jobs: Vec<SubmissionJob>,
    history_loaded: bool,
    unknown_notices: std::collections::BTreeSet<JobId>,
    partial_selection: crate::submission_partial::CopySelection,
    copy_sources: std::collections::BTreeMap<JobId, u64>,
    job_summary: queue_summary::QueueSummary,
    mappings: Vec<VerifiedReceiptMapping>,
    lifecycles: Vec<tallyline_submission::api::model::SubmissionLifecycle>,
    lifecycle_busy: bool,
    withdrawals: WithdrawalSnapshot,
    clearances: Vec<tallyline_submission::api::model::WithdrawalClearance>,
    lifecycle_account: Option<String>,
    waiting: Vec<SubmissionWait>,
    assessed_at: Option<tallyline_shared_kernel::api::model::Timestamp>,
    pending: Option<QueueCommand>,
    busy: Option<(JobId, u64)>,
    failure: Option<SubmissionApplicationError>,
}
impl SubmissionQueue {
    /// Publishes passive immutable compiled release context without dispatch authority.
    pub fn received_client_version(
        &mut self,
        version: Option<tallyline_shared_kernel::api::model::ReleaseVersion>,
    ) {
        self.client_version = version;
    }
    /// Replaces the verified copy sources and forgets selections whose evidence has expired.
    pub fn received_copy_sources(&mut self, sources: std::collections::BTreeMap<JobId, u64>) {
        if let Some(QueueCommand::Resolve {
            id,
            expected_revision,
            action,
        }) = &self.pending
            && action.requires_source()
            && sources.get(id) != Some(expected_revision)
        {
            self.completed(*id, *expected_revision);
        }
        for (id, revision) in &self.copy_sources {
            if sources.get(id) != Some(revision) {
                self.partial_selection.clear(*id);
            }
        }
        self.copy_sources = sources;
    }

    pub(crate) fn has_copy_source(&self, id: JobId, revision: u64) -> bool {
        self.copy_sources.get(&id) == Some(&revision)
    }

    fn can_copy(&self, job: &SubmissionJob) -> bool {
        self.has_copy_source(job.id(), job.revision())
    }

    pub(crate) fn unknown_notices(&self) -> impl Iterator<Item = JobId> + '_ {
        self.unknown_notices.iter().copied()
    }

    /// Retains the newest committed version of every received job.
    pub fn received(&mut self, jobs: Vec<SubmissionJob>) {
        let mut changed = false;
        for job in jobs {
            if let Some(old) = self.jobs.iter_mut().find(|old| old.id() == job.id()) {
                if job.revision() > old.revision() {
                    if !queue_summary::uncertain_delivery(&job) {
                        self.unknown_notices.remove(&job.id());
                    } else if old.phase() != JobPhase::OutcomeUnknown {
                        self.unknown_notices.insert(job.id());
                    }
                    self.partial_selection.clear(job.id());
                    self.copy_sources.remove(&job.id());
                    self.waiting.retain(|wait| wait.job != job.id());
                    *old = job;
                    changed = true;
                }
            } else {
                if self.history_loaded && queue_summary::uncertain_delivery(&job) {
                    self.unknown_notices.insert(job.id());
                }
                self.jobs.push(job);
                changed = true;
            }
        }
        self.history_loaded = true;
        if changed {
            self.mappings
                .retain(|mapping| self.jobs.iter().any(|job| mapping.matches_job(job)));
            self.jobs.sort_by_key(|job| std::cmp::Reverse(job.id()));
            self.job_summary = queue_summary::QueueSummary::from_jobs(&self.jobs);
        }
        if let Some((id, expected_revision)) = self.busy
            && self
                .jobs
                .iter()
                .any(|job| job.id() == id && job.revision() > expected_revision)
        {
            self.busy = None;
            self.pending = None;
            self.failure = None;
        }
    }
    /// Publishes committed authenticated-read quota holds without submission authority.
    pub fn received_authenticated_quotas(
        &mut self,
        quotas: Vec<tallyline_submission::api::model::TokenQuotaObservation>,
    ) {
        self.authenticated_quotas = quotas;
    }
    /// Publishes durable global service reasons without granting dispatch authority.
    pub fn received_service_fences(&mut self, fences: Vec<SubmissionServiceFence>) {
        self.service_fences = fences
            .into_iter()
            .filter(|fence| {
                fence.withdrawal().is_some()
                    || self
                        .jobs
                        .iter()
                        .find(|job| job.id() == fence.source())
                        .is_none_or(|job| {
                            job.revision() < fence.source_revision() || fence.matches_source(job)
                        })
            })
            .collect();
    }
    /// Retains waits only for the exact committed queued revision currently visible.
    pub fn received_waiting(&mut self, waiting: Vec<SubmissionWait>) {
        self.waiting = waiting
            .into_iter()
            .filter(|wait| {
                self.jobs.iter().any(|job| {
                    job.id() == wait.job
                        && job.revision() == wait.revision
                        && job.phase() == JobPhase::Queued
                })
            })
            .collect();
    }
    /// Retains the queue owner's injected assessment time without granting send authority.
    pub fn received_schedule_time(&mut self, at: tallyline_shared_kernel::api::model::Timestamp) {
        self.assessed_at = Some(at);
    }
    fn command_session(&self, job: &SubmissionJob) -> Option<u64> {
        if self.busy.is_some()
            || self.withdrawals.busy
            || self.lifecycle_account.as_ref() != Some(&job.request().header().account)
        {
            return None;
        }
        self.withdrawals.session
    }

    fn split_partition(&self, job: &SubmissionJob) -> Option<CooldownPartition> {
        if !self.service_fences.is_empty() || !self.authenticated_quotas.is_empty() {
            return None;
        }
        if !self.waiting.iter().any(|wait| {
            wait.job == job.id()
                && wait.revision == job.revision()
                && matches!(
                    wait.reason,
                    tallyline_submission::api::model::SubmissionWaitReason::CooldownUntil(_)
                )
        }) {
            return None;
        }
        let partition =
            tallyline_submission::api::SubmissionSchedule::cooldown_partition_with_clearances(
                job,
                &self.jobs,
                &self.clearances,
                self.assessed_at?,
            )
            .ok()?;
        (!partition.ready_rows().is_empty() && !partition.cooling_rows().is_empty())
            .then_some(partition)
    }
    /// Reports whether the current session can act on the two displayed cooldown groups.
    #[must_use]
    pub fn can_split(&self, id: JobId) -> bool {
        self.jobs.iter().any(|job| {
            job.id() == id
                && self.command_session(job).is_some()
                && self.split_partition(job).is_some()
        })
    }
    /// Publishes a persisted mapping only for the exact committed successful job already visible.
    pub fn received_mapping(&mut self, mapping: VerifiedReceiptMapping) -> bool {
        if !self.jobs.iter().any(|job| mapping.matches_job(job)) {
            return false;
        }
        if let Some(previous) = self
            .mappings
            .iter()
            .find(|previous| previous.job() == mapping.job())
        {
            return previous == &mapping;
        }
        self.mappings.push(mapping);
        true
    }
    /// Borrows verified identities only while their exact successful snapshot remains current.
    #[must_use]
    pub fn verified_receipts(&self, id: JobId) -> Option<&[VerifiedUexReport]> {
        let job = self.jobs.iter().find(|job| job.id() == id)?;
        self.mappings
            .iter()
            .find(|mapping| mapping.matches_job(job))
            .map(VerifiedReceiptMapping::receipts)
    }
    /// Borrows committed jobs, newest first, without inventing intermediate phases.
    #[must_use]
    pub fn jobs(&self) -> &[SubmissionJob] {
        &self.jobs
    }
    /// Returns whether this view can request cancellation of the current unsent job.
    #[must_use]
    pub fn can_cancel(&self, id: JobId) -> bool {
        self.busy.is_none()
            && self.jobs.iter().any(|job| {
                job.id() == id
                    && matches!(
                        job.phase(),
                        JobPhase::Queued | JobPhase::Held | JobPhase::Paused
                    )
                    && !matches!(
                        job.result().map(SubmissionResult::final_result),
                        Some(SubmissionResult::NeedsOutcomeCheck { .. })
                    )
            })
    }
    /// Queues at most one explicit version-bound cancellation.
    pub fn request_cancel(&mut self, id: JobId) -> bool {
        if !self.can_cancel(id) {
            return false;
        }
        let Some(job) = self.jobs.iter().find(|job| job.id() == id) else {
            return false;
        };
        let command = QueueCommand::Cancel {
            id,
            expected_revision: job.revision(),
        };
        self.enqueue(command)
    }
    /// Queues an explicit retry only for the exact eligible committed version.
    pub fn request_retry(&mut self, id: JobId) -> bool {
        if self.busy.is_some() {
            return false;
        }
        let Some(job) = self.jobs.iter().find(|job| {
            job.id() == id && (job.can_retry() || job.can_retry_after_update(self.client_version))
        }) else {
            return false;
        };
        let command = QueueCommand::Retry {
            id,
            expected_revision: job.revision(),
        };
        self.enqueue(command)
    }
    fn enqueue(&mut self, command: QueueCommand) -> bool {
        if self.busy.is_some() {
            return false;
        }
        self.busy = Some(command.identity());
        self.pending = Some(command);
        self.failure = None;
        true
    }
    /// Drains the bounded command for the application worker.
    pub fn take_command(&mut self) -> Option<QueueCommand> {
        self.pending.take()
    }
    /// Applies a passive failure only to the still outstanding exact command.
    pub fn failed(
        &mut self,
        id: JobId,
        expected_revision: u64,
        failure: SubmissionApplicationError,
    ) {
        if self.busy == Some((id, expected_revision)) {
            self.busy = None;
            self.pending = None;
            self.failure = Some(failure);
        }
    }
}

/// Shows committed submissions and returns the explicit action on the displayed revision.
pub fn show_submission_queue(
    ui: &mut egui::Ui,
    state: &mut SubmissionQueue,
    catalogue: &Catalogue,
    theme: tallyline_egui::Theme,
) -> Option<QueueCommand> {
    ui.heading(catalogue.label(Message::QueueTitle));
    let mut queue_action = None;
    for fence in &state.service_fences {
        if fence.withdrawal().is_some() {
            if let Some(command) = withdrawal::show_hold(ui, state, *fence, catalogue) {
                queue_action = Some(command);
            }
            continue;
        }
        ui.label(catalogue.label(match fence.cause() {
            SubmissionServiceCause::DailyQuota => Message::QueueGlobalDailyQuota,
            SubmissionServiceCause::AccountPause => Message::QueueGlobalAccountPause,
            SubmissionServiceCause::ApiChanged => Message::QueueGlobalApiChanged,
        }));
        if fence.cause() == SubmissionServiceCause::DailyQuota {
            crate::submission_quota::show(ui, fence.quota_reset(), catalogue);
        }
    }
    for observation in &state.authenticated_quotas {
        ui.label(catalogue.label(Message::QueueGlobalDailyQuota));
        crate::submission_quota::show(
            ui,
            observation
                .reset()
                .and_then(tallyline_submission::api::model::TokenQuotaReset::usable_reset),
            catalogue,
        );
    }
    if state.jobs.is_empty() {
        ui.label(catalogue.label(Message::QueueEmpty));
    }
    if let Some(failure) = state.failure {
        let key = match failure {
            SubmissionApplicationError::Missing => Message::QueueMissing,
            SubmissionApplicationError::Refused(_) => Message::QueueCannotCancel,
            SubmissionApplicationError::Repository(SubmissionRepositoryError::Conflict) => {
                Message::QueueChanged
            }
            SubmissionApplicationError::Repository(
                SubmissionRepositoryError::Invalid | SubmissionRepositoryError::Unavailable,
            ) => Message::QueueUnavailable,
        };
        ui.label(catalogue.label(key));
    }
    let mut unknown_action = None;
    let mut cancel = None;
    let mut retry = None;
    let mut selection = std::mem::take(&mut state.partial_selection);
    for job in &state.jobs {
        ui.push_id(job.id().0, |ui| {
            let header = job.request().header();
            ui.group(|ui| {
                ui.label(format!(
                    "{} {} · {} {} · {}",
                    catalogue.label(Message::QueueReport),
                    header.report.0,
                    catalogue.label(Message::QueueSubmission),
                    job.id().0,
                    header.account
                ));
                show_submission_mode(ui, header.mode, catalogue, theme);
                ui.label(catalogue.label(phase_key(job)));
                if let Some(wait) = state.waiting.iter().find(|wait| {
                    wait.job == job.id()
                        && wait.revision == job.revision()
                        && job.phase() == JobPhase::Queued
                }) {
                    crate::submission_waiting::show(ui, wait, catalogue);
                }
                let rows = job.request().rows().len();
                let attempts = job.attempts().len();
                ui.label(catalogue.queue_overview(
                    &crate::attachment_views::format_time(header.observed_at, catalogue),
                    rows,
                    attempts,
                ));
                if let Some(reason) = job.review_reason() {
                    ui.label(catalogue.label(review_reason_key(reason)));
                }
                show_result(ui, job, state.verified_receipts(job.id()), catalogue);
                if let Some(action) = lifecycle::show(ui, job, state, catalogue, theme) {
                    queue_action = Some(action);
                }
                let copy_available = state.can_copy(job);
                if !copy_available && job.can_offer_copy() {
                    ui.label(catalogue.label(Message::QueueCopyEvidence));
                }
                if let Some(action) = crate::submission_partial::show(
                    ui,
                    job,
                    catalogue,
                    state.busy.is_none(),
                    copy_available,
                    &mut selection,
                ) {
                    unknown_action = Some((job.id(), action));
                }
                if let Some(action) = crate::submission_unknown::show(
                    ui,
                    job,
                    &state.jobs,
                    catalogue,
                    state.busy.is_none(),
                    copy_available,
                ) {
                    unknown_action = Some((job.id(), action));
                }
                if let Some(action) = crate::submission_rejected::show(
                    ui,
                    job,
                    catalogue,
                    state.busy.is_none(),
                    copy_available,
                ) {
                    unknown_action = Some((job.id(), action));
                }
                if let Some(partition) = state.split_partition(job) {
                    let session = state.command_session(job);
                    let ready = partition
                        .ready_rows()
                        .iter()
                        .map(|row| row.0.to_string())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let cooling = partition
                        .cooling_rows()
                        .iter()
                        .map(|row| row.row().0.to_string())
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui.label(format!(
                        "{} {ready}",
                        catalogue.label(Message::QueueSplitReady)
                    ));
                    ui.label(format!(
                        "{} {cooling}",
                        catalogue.label(Message::QueueSplitCooling)
                    ));
                    for row in partition.cooling_rows() {
                        ui.label(format!(
                            "{} {} · {} {}",
                            catalogue.label(Message::QueueSplitRow),
                            row.row().0,
                            catalogue.label(Message::QueueSplitUntil),
                            crate::attachment_views::format_time(row.until(), catalogue)
                        ));
                    }
                    if ui
                        .add_enabled(
                            session.is_some(),
                            egui::Button::new(tallyline_egui::button_text(format!(
                                "{} {}",
                                catalogue.label(Message::QueueSplit),
                                job.id().0
                            ))),
                        )
                        .clicked()
                        && let Some(session) = session
                    {
                        queue_action = Some(QueueCommand::Split {
                            session,
                            id: job.id(),
                            expected_revision: job.revision(),
                            preview: partition,
                        });
                    }
                }
                let retry_policy = SubmissionRetrySettings::default();
                if queue_summary::quota_attempts_exhausted(job, &retry_policy) {
                    ui.label(catalogue.label(Message::QueueQuotaAttemptsExhausted));
                }
                if let Some(at) = retry_policy.automatic_retry_at(job, &state.jobs) {
                    ui.label(format!(
                        "{} {}",
                        catalogue.label(Message::QueueNextRetry),
                        crate::attachment_views::format_time(at, catalogue)
                    ));
                } else if job.phase() == JobPhase::Held
                    && job.can_retry()
                    && matches!(
                        job.result().map(SubmissionResult::final_result),
                        Some(
                            SubmissionResult::NotProcessed(_)
                                | SubmissionResult::RateLimitedCode(_)
                        )
                    )
                {
                    ui.label(catalogue.label(Message::QueueRetriesExhausted));
                }
                if (job.can_retry() || job.can_retry_after_update(state.client_version))
                    && ui
                        .add_enabled(
                            state.busy.is_none(),
                            egui::Button::new(tallyline_egui::button_text(format!(
                                "{} {}",
                                catalogue.label(
                                    if job.can_acknowledge_service_pause()
                                        || (matches!(
                                            job.phase(),
                                            JobPhase::Cancelled | JobPhase::Returned
                                        ) && job.can_retry_after_update(state.client_version))
                                    {
                                        Message::QueueRetryQueue
                                    } else {
                                        Message::QueueRetryNow
                                    }
                                ),
                                job.id().0
                            ))),
                        )
                        .clicked()
                {
                    retry = Some(job.id());
                }
                if matches!(
                    job.phase(),
                    JobPhase::Queued | JobPhase::Sending | JobPhase::Held | JobPhase::Paused
                ) && ui
                    .add_enabled(
                        state.can_cancel(job.id()),
                        egui::Button::new(tallyline_egui::button_text(format!(
                            "{} {}",
                            catalogue.label(Message::QueueCancel),
                            job.id().0
                        ))),
                    )
                    .clicked()
                {
                    cancel = Some(job.id());
                }
            });
        });
    }
    state.partial_selection = selection;
    if let Some((id, action)) = unknown_action {
        state.request_resolution(id, action);
    }
    if let Some(id) = cancel {
        state.request_cancel(id);
    }
    if let Some(id) = retry {
        state.request_retry(id);
    }
    if let Some(command) = queue_action {
        state.enqueue(command);
    }
    state.take_command()
}

/// Draws the fixed submission mode with its dedicated design-system tokens.
pub fn show_submission_mode(
    ui: &mut egui::Ui,
    mode: SubmissionMode,
    catalogue: &Catalogue,
    theme: tallyline_egui::Theme,
) {
    let palette = match theme {
        tallyline_egui::Theme::Dark => tallyline_egui::tokens::DARK,
        tallyline_egui::Theme::Light => tallyline_egui::tokens::LIGHT,
        tallyline_egui::Theme::HighContrast => tallyline_egui::tokens::HIGH_CONTRAST,
    };
    let (key, foreground, background) = match mode {
        SubmissionMode::DryRun => (Message::QueueDryRun, "env-test-fg", "env-test-bg"),
        SubmissionMode::Production => (
            Message::QueueProduction,
            "env-production-fg",
            "env-production-bg",
        ),
    };
    ui.add(tallyline_egui::Chip {
        text: catalogue.label(key),
        foreground: palette
            .color(foreground)
            .unwrap_or_else(|| ui.visuals().text_color()),
        background: palette
            .color(background)
            .unwrap_or(egui::Color32::TRANSPARENT),
    });
}
fn phase_key(job: &SubmissionJob) -> Message {
    match job.phase() {
        JobPhase::Queued => Message::QueueQueued,
        JobPhase::Sending => Message::QueueSending,
        JobPhase::Held => Message::QueueHeld,
        JobPhase::Rejected => Message::QueueRejected,
        JobPhase::Paused => Message::QueuePaused,
        JobPhase::Succeeded => match job.request().header().mode {
            SubmissionMode::DryRun => Message::QueueTestSucceeded,
            SubmissionMode::Production => Message::QueueSubmitted,
        },
        JobPhase::PartiallyAccepted => Message::QueuePartial,
        JobPhase::OutcomeUnknown => Message::QueueUnknown,
        JobPhase::Returned => Message::QueueReturned,
        JobPhase::Cancelled => Message::QueueCancelled,
    }
}
fn show_result(
    ui: &mut egui::Ui,
    job: &SubmissionJob,
    verified: Option<&[VerifiedUexReport]>,
    catalogue: &Catalogue,
) {
    if let Some(receipts) = verified {
        show_verified(ui, receipts, catalogue);
        return;
    }
    let Some(result) = job.result() else {
        return;
    };
    show_closed_result(ui, result, catalogue);
}
fn show_closed_result(ui: &mut egui::Ui, result: &SubmissionResult, catalogue: &Catalogue) {
    match result {
        SubmissionResult::AccountRefusal {
            code,
            reason,
            check,
            outcome,
            ..
        } => {
            if let Some(code) = code {
                ui.label(code.as_str());
            }
            if matches!(check, SubmissionAccountCheck::Pending) {
                ui.label(catalogue.label(Message::QueueAccountCheckPending));
            } else {
                show_closed_result(
                    ui,
                    &SubmissionResult::Paused(match check {
                        SubmissionAccountCheck::Completed(action) => *action,
                        SubmissionAccountCheck::Pending | SubmissionAccountCheck::NotRequired => {
                            *reason
                        }
                    }),
                    catalogue,
                );
            }
            if !matches!(
                outcome.as_ref(),
                SubmissionResult::Paused(_) | SubmissionResult::PausedCode { .. }
            ) {
                show_closed_result(ui, outcome, catalogue);
            }
        }
        SubmissionResult::PausedCode { code, reason } => {
            ui.label(code.as_str());
            show_closed_result(ui, &SubmissionResult::Paused(*reason), catalogue);
        }
        SubmissionResult::DuplicateEvidence(previous) => {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueuePossiblyReceived),
                previous.0
            ));
        }
        SubmissionResult::Returned(SubmissionReturnReason::PossiblyAlreadyReceived) => {
            ui.label(catalogue.label(Message::QueuePossiblyReceived));
        }
        SubmissionResult::RateLimitedCode(code) => {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueueRateLimited),
                code.as_str()
            ));
        }
        SubmissionResult::NotProcessed(NotProcessed::RateLimited | NotProcessed::RowBudget) => {
            ui.label(catalogue.label(Message::QueueRateLimited));
        }
        SubmissionResult::NotProcessed(NotProcessed::ImageUpload | NotProcessed::ImageStorage) => {
            ui.label(catalogue.label(Message::QueueImageUnavailable));
        }
        SubmissionResult::NotProcessed(
            NotProcessed::DailyQuota | NotProcessed::DailyQuotaUntil(_),
        ) => {
            ui.label(catalogue.label(Message::QueueDailyQuota));
        }
        SubmissionResult::Rechecked { code, outcome } => {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueueCheckedCode),
                code.as_str()
            ));
            show_closed_result(ui, outcome, catalogue);
        }
        SubmissionResult::PartialError { code, row, .. } => {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueuePartialError),
                code.as_str()
            ));
            if let Some(row) = row {
                ui.label(format!(
                    "{} {}",
                    catalogue.label(Message::QueueFailedRow),
                    row + 1
                ));
            }
        }
        SubmissionResult::NeedsOutcomeCheck { code, .. } => {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueueReceiptCheckRequired),
                code.as_str()
            ));
        }
        SubmissionResult::Rejected(refusal) => {
            let code = refusal.code();
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueueRejectedCode),
                code.as_str()
            ));
            ui.label(catalogue.label(
                if refusal.correction() == SubmissionCorrection::ReviewClient {
                    Message::QueuePermanentAction
                } else {
                    Message::QueueInvalidGameVersion
                },
            ));
        }
        SubmissionResult::Returned(SubmissionReturnReason::MaxRowsExceeded) => {
            ui.label(catalogue.label(Message::QueueMaxRowsExceeded));
        }
        SubmissionResult::Returned(SubmissionReturnReason::TerminalNotFound) => {
            ui.label(catalogue.label(Message::QueueTerminalNotFound));
        }
        SubmissionResult::Returned(
            SubmissionReturnReason::InvalidScreenshot | SubmissionReturnReason::ScreenshotTooLarge,
        ) => {
            ui.label(catalogue.label(Message::QueueInvalidScreenshot));
        }
        SubmissionResult::Held(reason) => {
            ui.label(catalogue.label(match reason {
                SubmissionHoldReason::AcceptanceClosed => Message::QueueAcceptanceClosed,
                SubmissionHoldReason::Cooldown => Message::QueueDuplicateCooldown,
                SubmissionHoldReason::ApiChanged => Message::QueueApiChanged,
            }));
        }
        SubmissionResult::VersionLockedOut(_) => {
            show_closed_result(
                ui,
                &SubmissionResult::Paused(SubmissionPauseReason::UpdateRequired),
                catalogue,
            );
        }
        SubmissionResult::Paused(reason) => {
            ui.label(catalogue.label(match reason {
                SubmissionPauseReason::AppToken => Message::QueueAppToken,
                SubmissionPauseReason::UpdateRequired => Message::QueueUpdateRequired,
                SubmissionPauseReason::KeyChecked => Message::QueueKeyChecked,
                SubmissionPauseReason::Reauthenticate => Message::QueueReauthenticate,
                SubmissionPauseReason::KeyCheckUnavailable => Message::QueueKeyCheckUnavailable,
            }));
        }
        SubmissionResult::NotProcessed(NotProcessed::ServiceUnavailable) => {
            ui.label(catalogue.label(Message::QueueServiceUnavailable));
        }
        SubmissionResult::DryRunSucceeded => {
            ui.label(catalogue.label(Message::QueueNoUexIds));
        }
        SubmissionResult::ProductionSucceeded(receipts) => {
            show_verified(ui, receipts, catalogue);
        }
        SubmissionResult::ProductionAccepted(ids) | SubmissionResult::Partial(ids) => {
            for id in ids {
                ui.label(format!(
                    "{} {} · {}",
                    catalogue.label(Message::QueueUnverifiedId),
                    id.id(),
                    crate::attachment_views::format_time(id.date_added(), catalogue)
                ));
            }
        }
        SubmissionResult::Returned(SubmissionReturnReason::PreflightChanged) => {
            ui.label(catalogue.label(Message::QueuePreflightChanged));
        }
        SubmissionResult::Unknown => {
            ui.label(catalogue.label(Message::QueueNoReplay));
        }
        SubmissionResult::Returned(SubmissionReturnReason::ScreenshotRequired) => {
            ui.label(catalogue.label(Message::QueueScreenshotRequired));
        }
        SubmissionResult::Returned(SubmissionReturnReason::InvalidObservationTime) => {
            ui.label(catalogue.label(Message::QueueInvalidObservationTime));
        }
        SubmissionResult::NotProcessed(NotProcessed::ConnectFailure) => {
            ui.label(catalogue.label(Message::QueueConnectFailure));
        }
    }
}
fn show_verified(ui: &mut egui::Ui, receipts: &[VerifiedUexReport], catalogue: &Catalogue) {
    for receipt in receipts {
        ui.label(format!(
            "{} {} · {} {}",
            catalogue.label(Message::QueueVerifiedId),
            receipt.id(),
            catalogue.label(Message::QueueRow),
            receipt.row().0
        ));
    }
}

pub(crate) fn review_reason_key(reason: SendReturnReason) -> Message {
    use tallyline_submission::api::model::SendReturnReason;
    match reason {
        SendReturnReason::ReviewRequired => Message::QueueReviewRequired,
        SendReturnReason::GameVersionChanged => Message::QueueVersionChanged,
        SendReturnReason::ObservationAgeUnconfirmed => Message::QueueAgeUnconfirmed,
        SendReturnReason::ObservationTooOld => Message::QueueObservationTooOld,
        SendReturnReason::ObservationInFuture => Message::QueueObservationInFuture,
    }
}

impl SubmissionQueue {
    /// Queues one explicit resolution action against the exact displayed partial or unknown origin.
    pub fn request_resolution(&mut self, id: JobId, action: ResolutionQueueAction) -> bool {
        if self.busy.is_some() {
            return false;
        }
        let Some(job) = self
            .jobs
            .iter()
            .find(|job| job.id() == id && action.eligible(job, self.can_copy(job)))
        else {
            return false;
        };
        let command = QueueCommand::Resolve {
            id,
            expected_revision: job.revision(),
            action,
        };
        self.enqueue(command)
    }

    pub(crate) fn completed(&mut self, id: JobId, expected_revision: u64) {
        if self.busy == Some((id, expected_revision)) {
            self.busy = None;
            self.pending = None;
        }
    }
}

mod lifecycle;
mod queue_summary;
mod withdrawal;
mod withdrawal_status;
pub use withdrawal::WithdrawalSnapshot;
