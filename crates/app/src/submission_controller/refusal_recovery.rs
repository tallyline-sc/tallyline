// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Durable-first account and receipt GET recovery with local-only save retries.

use super::SubmissionControlError;
use super::queue_state::QueueState;
use crate::api::HttpClient;
use crate::api::model::HttpAdmissionFailure;
use std::collections::BTreeMap;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{
    JobId, RefusalRead, ReleaseToken, SubmissionAccountCheck, SubmissionCommand, SubmissionJob,
    SubmissionResult,
};
use tallyline_submission::api::{CredentialApplication, SubmissionJobRepository};
use tokio::sync::oneshot;

struct CheckWork {
    job: SubmissionJob,
    kind: RefusalRead,
    pending: oneshot::Receiver<Option<SubmissionResult>>,
    result: Option<SubmissionResult>,
}
struct LastRead {
    attempt: usize,
    finished_at: Timestamp,
}
#[derive(Default)]
pub(super) struct RefusalRecovery {
    work: Option<CheckWork>,
    last_read: BTreeMap<(JobId, RefusalRead), LastRead>,
}
impl RefusalRecovery {
    fn record_read(&mut self, work: &CheckWork, finished_at: Timestamp) {
        self.last_read.insert(
            (work.job.id(), work.kind),
            LastRead {
                attempt: work.job.attempts().len(),
                finished_at,
            },
        );
    }

    pub(super) fn advance(
        &mut self,
        store: &mut SqliteReferenceCache,
        client: &HttpClient,
        queue: &mut QueueState,
        clock: &dyn Clock,
        credentials: &CredentialApplication,
        token: Option<&ReleaseToken>,
    ) -> Result<bool, SubmissionControlError> {
        if let Some(mut work) = self.work.take() {
            if work.result.is_none() {
                match work.pending.try_recv() {
                    Ok(Some(result)) => work.result = Some(result),
                    Ok(None) | Err(oneshot::error::TryRecvError::Closed) => {
                        self.record_read(&work, clock.now());
                        return Ok(false);
                    }
                    Err(oneshot::error::TryRecvError::Empty) => {
                        self.work = Some(work);
                        return Ok(false);
                    }
                }
            }
            let current = match SubmissionJobRepository::load(store, work.job.id()) {
                Ok(Some(current)) => current,
                Ok(None) => return Err(SubmissionControlError::Invalid),
                Err(error) => {
                    self.work = Some(work);
                    return Err(SubmissionControlError::Repository(error));
                }
            };
            if current.revision() != work.job.revision() {
                if current.request() != work.job.request()
                    || current.attempts() != work.job.attempts()
                    || current.result() != work.job.result()
                    || current.phase() != work.job.phase()
                    || work.job.service_pause_acknowledged()
                    || !current.service_pause_acknowledged()
                    || work.job.revision().checked_add(1) != Some(current.revision())
                {
                    return Err(SubmissionControlError::Conflict);
                }
                work.job = current;
            }
            let result = work
                .result
                .as_ref()
                .ok_or(SubmissionControlError::Invalid)?;
            let command = match work.kind {
                RefusalRead::Receipt => SubmissionCommand::ResolveOutcomeCheck {
                    result: result.clone(),
                },
                RefusalRead::Account => {
                    let original = work
                        .job
                        .result()
                        .and_then(SubmissionResult::account_evidence)
                        .ok_or(SubmissionControlError::Invalid)?;
                    let checked = result
                        .account_evidence()
                        .ok_or(SubmissionControlError::Invalid)?;
                    if checked.code() != original.code()
                        || checked.http_status() != original.http_status()
                        || checked.original_action() != original.original_action()
                    {
                        return Err(SubmissionControlError::Conflict);
                    }
                    let SubmissionAccountCheck::Completed(reason) = checked.check() else {
                        return Err(SubmissionControlError::Invalid);
                    };
                    SubmissionCommand::ResolveAccountCheck(reason)
                }
            };
            let change = work
                .job
                .apply(command)
                .map_err(SubmissionControlError::Refused)?;
            if let Err(error) = SubmissionJobRepository::save(store, &change) {
                self.work = Some(work);
                return Err(SubmissionControlError::Repository(error));
            }
            self.record_read(&work, clock.now());
            let committed = change.into_state();
            super::failure_diagnostics::record(&committed);
            queue.update(committed);
            return Ok(true);
        }
        for (job, check) in queue
            .jobs()
            .iter()
            .flat_map(|job| job.refusal_checks().map(move |check| (job, check)))
        {
            let kind = check.kind();
            let previous = self
                .last_read
                .get(&(job.id(), kind))
                .filter(|read| read.attempt == job.attempts().len())
                .map(|read| read.finished_at);
            if !check.due(clock.now(), previous) {
                continue;
            }
            let Some(values) = credentials.credentials_for(&job.request().header().account) else {
                continue;
            };
            let pending = match client.begin_refusal_recheck(
                job,
                kind,
                values,
                token.map(ReleaseToken::for_validation),
            ) {
                Ok(Some(pending)) => pending,
                Ok(None) => continue,
                Err(HttpAdmissionFailure::Busy) => break,
                Err(HttpAdmissionFailure::InvalidJob) => {
                    return Err(SubmissionControlError::Invalid);
                }
                Err(HttpAdmissionFailure::Stopped) => {
                    return Err(SubmissionControlError::Unavailable);
                }
            };
            self.work = Some(CheckWork {
                job: job.clone(),
                kind,
                pending,
                result: None,
            });
            break;
        }
        Ok(false)
    }
}
