// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Private typed proxies whose HTTP work belongs to one long-lived driver.

use crate::api::model::HttpAdmissionFailure;
use crate::http_protocol::Command;
use tallyline_adapter_uex::api::model::{PreparedUexSubmission, ServerTimeTracker};
use tallyline_adapter_uex::api::{ReadError, SecretKey};
use tallyline_reference_data::api::ReferenceDataFetcher;
use tallyline_reference_data::api::model::{
    ConnectionResult, Endpoint, EndpointData, TerminalPriors,
};
use tallyline_shared_kernel::api::model::TerminalId;
use tallyline_submission::api::model::{
    CredentialFailure, CredentialValues, PayloadHash, PreparationFailure, SubmissionPauseReason,
    SubmissionRequest, SubmissionResult, ValidatedAccount,
};
use tallyline_submission::api::model::{RefusalRead, SubmissionJob, VerifiedUexReport};
use tallyline_submission::api::{CredentialValidator, SubmissionGateway};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::oneshot::Receiver;
use tokio::sync::{mpsc, oneshot};

/// A bounded private handle without secret, body or query diagnostics.
#[derive(Clone)]
pub struct HttpClient {
    pub(crate) requests: mpsc::Sender<Command>,
    pub(crate) server_time: Option<ServerTimeTracker>,
    pub(crate) quota: std::sync::Arc<std::sync::Mutex<crate::http_quota::HttpQuota>>,
}

/// A single diagnostic reply that can be inspected without blocking the settings worker.
pub struct PendingConnectionTest(Option<Receiver<ConnectionResult>>);

impl PendingConnectionTest {
    /// Takes the result once, treating a closed channel as an unavailable worker.
    pub fn poll_result(&mut self) -> Option<ConnectionResult> {
        let result = match self.0.as_mut()?.try_recv() {
            Ok(result) => result,
            Err(oneshot::error::TryRecvError::Empty) => return None,
            Err(oneshot::error::TryRecvError::Closed) => ConnectionResult::Unavailable,
        };
        self.0 = None;
        Some(result)
    }
}

impl ReferenceDataFetcher for HttpClient {
    type Error = ReadError;
    async fn fetch(&self, endpoint: Endpoint) -> Result<EndpointData, ReadError> {
        let (reply, result) = oneshot::channel();
        self.requests
            .send(Command::Fetch(endpoint, reply))
            .await
            .map_err(|_| unavailable())?;
        result.await.map_err(|_| unavailable())?
    }
    async fn fetch_terminal_priors(
        &self,
        terminals: &[TerminalId],
    ) -> Result<Vec<TerminalPriors>, ReadError> {
        let (reply, result) = oneshot::channel();
        self.requests
            .send(Command::Priors(terminals.to_vec(), reply))
            .await
            .map_err(|_| unavailable())?;
        result.await.map_err(|_| unavailable())?
    }
}
impl CredentialValidator for HttpClient {
    fn is_available(&self) -> bool {
        self.quota.lock().is_ok_and(|quota| quota.ready())
    }

    async fn validate(
        &self,
        values: &CredentialValues,
    ) -> Result<ValidatedAccount, CredentialFailure> {
        if !self.is_available() {
            return Err(CredentialFailure::Unavailable);
        }
        let (reply, result) = oneshot::channel();
        self.requests
            .send(Command::Validate(values.clone(), reply))
            .await
            .map_err(|_| CredentialFailure::Unavailable)?;
        result.await.map_err(|_| CredentialFailure::Unavailable)?
    }
}
impl SubmissionGateway for HttpClient {
    type Prepared = PreparedUexSubmission;
    fn prepare(
        &self,
        request: &SubmissionRequest,
    ) -> Result<(Self::Prepared, PayloadHash), PreparationFailure> {
        self.prepare_with_screenshot(request, None)
    }
    async fn submit(
        &self,
        prepared: Self::Prepared,
        values: &CredentialValues,
        release_token: Option<&str>,
    ) -> SubmissionResult {
        let (reply, result) = oneshot::channel();
        if self
            .requests
            .send(Command::Submit(
                prepared,
                values.clone(),
                release_token.map(str::to_owned),
                reply,
            ))
            .await
            .is_err()
        {
            return SubmissionResult::Unknown;
        }
        result.await.unwrap_or(SubmissionResult::Unknown)
    }
}
fn unavailable() -> ReadError {
    ReadError::Transport("shared HTTP driver is unavailable".to_owned())
}

impl HttpClient {
    pub(crate) fn quota_blocks(
        &self,
        proof: &tallyline_submission::api::model::TokenAdmission,
    ) -> bool {
        self.quota.lock().map_or(true, |quota| quota.blocks(proof))
    }
    pub(crate) fn take_quota_observations(
        &self,
    ) -> Result<
        Vec<tallyline_submission::api::model::TokenQuotaObservation>,
        crate::api::SubmissionControlError,
    > {
        self.quota
            .lock()
            .map(|mut quota| quota.take())
            .map_err(|_| crate::api::SubmissionControlError::Unavailable)
    }
    pub(crate) fn replace_quota_holds(
        &self,
        holds: Vec<tallyline_submission::api::model::TokenQuotaObservation>,
        post_fences: &[tallyline_submission::api::model::SubmissionServiceFence],
    ) -> Result<(), crate::api::SubmissionControlError> {
        self.quota
            .lock()
            .map(|mut quota| quota.replace_holds(holds, post_fences))
            .map_err(|_| crate::api::SubmissionControlError::Unavailable)
    }

    pub(crate) fn quota_time(&self) -> Option<tallyline_shared_kernel::api::model::Timestamp> {
        self.server_time.as_ref()?.current()
    }
    /// Prepares the workflow-validated private crop on its bounded CPU worker.
    ///
    /// # Errors
    /// Refuses malformed or excessive screenshot data and unsupported payload values.
    pub fn prepare_with_screenshot(
        &self,
        request: &SubmissionRequest,
        screenshot: Option<&str>,
    ) -> Result<(PreparedUexSubmission, PayloadHash), PreparationFailure> {
        let observed = request.header().observed_at;
        let date_added = self
            .server_time
            .as_ref()
            .map_or(observed, |tracker| tracker.clamp(observed));
        PreparedUexSubmission::new_with_screenshot(request, date_added, screenshot)
    }
}

impl tallyline_submission::api::SubmissionReceiptVerifier for HttpClient {
    async fn verify_receipts(
        &self,
        job: &SubmissionJob,
        values: &CredentialValues,
        release_token: Option<&str>,
    ) -> Option<Vec<VerifiedUexReport>> {
        if self.quota_blocks(values.token_admission()) {
            return None;
        }
        let (reply, result) = oneshot::channel();
        self.requests
            .send(Command::VerifyReceipts(
                job.clone(),
                values.clone(),
                release_token.map(str::to_owned),
                reply,
            ))
            .await
            .ok()?;
        result.await.ok().flatten()
    }
}

impl HttpClient {
    /// Admits one optional receipt read without waiting for I/O or exposing credentials in its reply.
    ///
    /// # Errors
    /// Refuses non-successful jobs, a full command queue or a stopped shared driver.
    pub fn begin_receipt_verification(
        &self,
        job: &SubmissionJob,
        values: &CredentialValues,
        release_token: Option<&str>,
    ) -> Result<crate::api::PendingReceiptVerification, crate::api::model::HttpAdmissionFailure>
    {
        use crate::api::model::HttpAdmissionFailure;
        use tallyline_submission::api::model::JobPhase;
        if job.phase() != JobPhase::Succeeded
            || !matches!(job.result(), Some(SubmissionResult::ProductionAccepted(_)))
        {
            return Err(HttpAdmissionFailure::InvalidJob);
        }
        if self.quota_blocks(values.token_admission()) {
            return Err(HttpAdmissionFailure::Busy);
        }
        let (reply, result) = oneshot::channel();
        self.requests
            .try_send(Command::VerifyReceipts(
                job.clone(),
                values.clone(),
                release_token.map(str::to_owned),
                reply,
            ))
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => HttpAdmissionFailure::Busy,
                mpsc::error::TrySendError::Closed(_) => HttpAdmissionFailure::Stopped,
            })?;
        Ok(crate::receipt_lookup::PendingReceiptVerification::new(
            job.clone(),
            result,
        ))
    }
}

impl HttpClient {
    /// Requests the sole ready POST route before preparing or committing an attempt.
    /// This bounded command carries no credentials, body or mutable Report data.
    ///
    /// # Errors
    /// Refuses a full command queue or stopped driver without recording an attempt.
    pub fn begin_submission_reservation(
        &self,
    ) -> Result<crate::api::PendingSubmissionReservation, crate::api::model::HttpAdmissionFailure>
    {
        use crate::api::model::HttpAdmissionFailure;
        let (reply, result) = oneshot::channel();
        self.requests
            .try_send(Command::ReserveSubmission(reply))
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => HttpAdmissionFailure::Busy,
                mpsc::error::TrySendError::Closed(_) => HttpAdmissionFailure::Stopped,
            })?;
        Ok(crate::submission_slot::PendingSubmissionReservation::new(
            result,
        ))
    }
}

impl HttpClient {
    /// Queues a credential-free test on the shared HTTP driver.
    ///
    /// # Errors
    /// Returns busy for a full queue or stopped when the driver has closed.
    pub fn begin_connection_test(&self) -> Result<PendingConnectionTest, HttpAdmissionFailure> {
        let permit = self.read_permit()?;
        let (reply, result) = oneshot::channel();
        permit.send(Command::TestConnection(reply));
        Ok(PendingConnectionTest(Some(result)))
    }

    fn read_permit(&self) -> Result<mpsc::Permit<'_, Command>, HttpAdmissionFailure> {
        self.requests.try_reserve().map_err(|error| match error {
            TrySendError::Full(()) => HttpAdmissionFailure::Busy,
            TrySendError::Closed(()) => HttpAdmissionFailure::Stopped,
        })
    }

    pub(crate) fn begin_account_recheck(
        &self,
        values: &CredentialValues,
        account: &str,
    ) -> Result<Receiver<SubmissionPauseReason>, HttpAdmissionFailure> {
        let permit = self.read_permit()?;
        let (reply, result) = oneshot::channel();
        permit.send(Command::RecheckAccount(
            SecretKey::new(values.secret_key()),
            account.to_owned(),
            reply,
        ));
        Ok(result)
    }

    pub(crate) fn begin_refusal_recheck(
        &self,
        job: &SubmissionJob,
        kind: RefusalRead,
        values: &CredentialValues,
        release_token: Option<&str>,
    ) -> Result<Option<Receiver<Option<SubmissionResult>>>, HttpAdmissionFailure> {
        job.refusal_check(kind)
            .ok_or(HttpAdmissionFailure::InvalidJob)?;
        if kind == RefusalRead::Receipt && self.quota_blocks(values.token_admission()) {
            return Ok(None);
        }
        let permit = self.read_permit()?;
        let (reply, result) = oneshot::channel();
        permit.send(Command::RecheckRefusal(
            job.clone(),
            kind,
            values.clone(),
            release_token.map(str::to_owned),
            reply,
        ));
        Ok(Some(result))
    }
}

impl HttpClient {
    pub(crate) fn begin_row_receipt_verification(
        &self,
        job: &SubmissionJob,
        values: &CredentialValues,
        release_token: Option<&str>,
    ) -> Result<Receiver<Option<Vec<VerifiedUexReport>>>, HttpAdmissionFailure> {
        use crate::api::model::HttpAdmissionFailure;
        if self.quota_blocks(values.token_admission()) {
            return Err(HttpAdmissionFailure::Busy);
        }
        let (reply, result) = oneshot::channel();
        self.requests
            .try_send(Command::VerifyRowReceipts(
                job.clone(),
                values.clone(),
                release_token.map(str::to_owned),
                reply,
            ))
            .map_err(|error| match error {
                TrySendError::Full(_) => HttpAdmissionFailure::Busy,
                TrySendError::Closed(_) => HttpAdmissionFailure::Stopped,
            })?;
        Ok(result)
    }
}

impl HttpClient {
    pub(crate) fn begin_lifecycle_read(
        &self,
        batch: tallyline_submission::api::model::LifecycleReadBatch,
        values: &CredentialValues,
        release_token: Option<&str>,
    ) -> Result<
        Receiver<
            Result<
                tallyline_submission::api::model::LifecycleReadResponse,
                tallyline_submission::api::model::LifecycleReadFailure,
            >,
        >,
        HttpAdmissionFailure,
    > {
        if self.quota_blocks(values.token_admission()) {
            return Err(HttpAdmissionFailure::Busy);
        }
        let (reply, result) = oneshot::channel();
        self.requests
            .try_send(Command::ReadLifecycle(
                batch,
                values.clone(),
                release_token.map(str::to_owned),
                reply,
            ))
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => HttpAdmissionFailure::Busy,
                mpsc::error::TrySendError::Closed(_) => HttpAdmissionFailure::Stopped,
            })?;
        Ok(result)
    }
}

impl HttpClient {
    pub(crate) fn begin_withdrawal(
        &self,
        claim: tallyline_submission::api::model::WithdrawalClaim,
        values: &CredentialValues,
        token: Option<&str>,
    ) -> Result<
        Receiver<
            Result<
                tallyline_submission::api::model::WithdrawalResponse,
                tallyline_submission::api::model::WithdrawalFailure,
            >,
        >,
        HttpAdmissionFailure,
    > {
        if self.quota_blocks(values.token_admission()) {
            return Err(HttpAdmissionFailure::Busy);
        }
        let (reply, receiver) = oneshot::channel();
        self.requests
            .try_send(Command::WithdrawRow(
                claim,
                values.clone(),
                token.map(str::to_owned),
                reply,
            ))
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => HttpAdmissionFailure::Busy,
                mpsc::error::TrySendError::Closed(_) => HttpAdmissionFailure::Stopped,
            })?;
        Ok(receiver)
    }
}
