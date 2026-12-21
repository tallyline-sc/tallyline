// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! UEX client settings, credentials, request outcomes and the read and dry-run operations.

pub mod model;

pub use crate::report_type::{parse_report_type, report_type_name};

use std::fmt;
use tallyline_reference_data::api::model::{Terminal, UEX_STATUS_RESOURCE};

use crate::transport::Transport;
use crate::wire;
use model::{
    DryRunReport, GameVersions, PriceRow, ReportAccess, StatusLevels, SubmitSuccess, TerminalId,
    UexAccount,
};

pub use crate::reader_settings::{
    ClientIdentity, EXPERT_HOST_WARNING, ReaderSettings, SettingsError,
};
pub use crate::transport_error::{BuildError, ReadError, RejectedData};

/// The user's UEX secret key, sent as the `secret-key` header; masked in debug output.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretKey(String);

impl SecretKey {
    /// Wraps the secret key.
    #[must_use]
    pub fn new(key: &str) -> Self {
        Self(key.to_owned())
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretKey(***)")
    }
}

/// The user's own UEX app token, sent as `Authorization: Bearer`; masked in debug output.
#[derive(Clone, PartialEq, Eq)]
pub struct AppToken(String);

impl AppToken {
    /// Wraps the app token.
    #[must_use]
    pub fn new(token: &str) -> Self {
        Self(token.to_owned())
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AppToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AppToken(***)")
    }
}

/// The UEX API 2.0 reader permits GET requests with capped bodies and refuses redirects.
#[derive(Debug)]
pub struct UexReader {
    pub(crate) transport: Transport,
    pub(crate) quota_observations:
        std::sync::Mutex<tallyline_submission::api::model::TokenQuotaObservations>,
    pub(crate) read_gate: Option<AuthenticatedReadGate>,
}

/// The UEX submission client. Its only write operation is a `data_submit` dry run.
#[derive(Debug)]
pub struct UexSubmitter {
    transport: Transport,
}

impl UexSubmitter {
    /// Builds the submitter with the same TLS and response safeguards as [`UexReader`].
    ///
    /// # Errors
    ///
    /// [`BuildError::Tls`] or [`BuildError::Client`] when the TLS stack or HTTP client fails.
    pub fn new(settings: &ReaderSettings) -> Result<Self, BuildError> {
        Ok(Self {
            transport: Transport::new(settings)?,
        })
    }

    /// Submits a report with `is_production=0` and parses the success response.
    ///
    /// # Errors
    ///
    /// Returns a [`ReadError`] for an HTTP, UEX-envelope, or response-shape failure.
    pub async fn dry_run(
        &self,
        token: &AppToken,
        key: &SecretKey,
        report: &DryRunReport,
    ) -> Result<SubmitSuccess, ReadError> {
        let bearer = format!("Bearer {}", token.expose());
        let data = self
            .transport
            .post(
                "data_submit/",
                report,
                &[("authorization", &bearer), ("secret-key", key.expose())],
            )
            .await?;
        serde_json::from_value(data).map_err(|error| ReadError::Malformed {
            detail: format!("data_submit success data: {error}"),
        })
    }
}

impl UexReader {
    /// Builds a shared client whose response parsing uses the application's bounded CPU worker.
    ///
    /// # Errors
    /// Returns the same TLS or client initialisation failure as the standalone constructor.
    pub fn new_with_processor(
        settings: &ReaderSettings,
        processor: ResponseProcessor,
    ) -> Result<Self, BuildError> {
        Ok(Self {
            transport: Transport::new(settings)?.with_processor(processor),
            quota_observations: Default::default(),
            read_gate: None,
        })
    }
    /// Adds shared response-date tracking without replacing the injected processing boundary.
    #[must_use]
    pub fn with_server_time(mut self, tracker: model::ServerTimeTracker) -> Self {
        self.transport = self.transport.with_server_time(tracker);
        self
    }
    /// Builds the shared client with an owned injected-clock response-date tracker.
    ///
    /// # Errors
    /// Returns the same TLS or client initialisation failure as the ordinary constructor.
    pub fn new_with_server_time(
        settings: &ReaderSettings,
        tracker: model::ServerTimeTracker,
    ) -> Result<Self, BuildError> {
        Ok(Self {
            transport: Transport::new(settings)?.with_server_time(tracker),
            quota_observations: Default::default(),
            read_gate: None,
        })
    }
    /// Builds the client with the `aws-lc-rs` crypto provider and the platform verifier.
    ///
    /// # Errors
    ///
    /// [`BuildError::Tls`] or [`BuildError::Client`] when the TLS stack or the client fails.
    pub fn new(settings: &ReaderSettings) -> Result<Self, BuildError> {
        let transport = Transport::new(settings)?;
        Ok(Self {
            transport,
            quota_observations: Default::default(),
            read_gate: None,
        })
    }

    /// Reads selectable commodity terminals without credentials or LIVE filtering.
    ///
    /// # Errors
    /// Returns a transport, envelope or malformed-reference failure.
    pub async fn terminals(&self) -> Result<Vec<Terminal>, ReadError> {
        let data = self
            .transport
            .get("terminals/", &[("type", "commodity")], &[])
            .await?;
        self.transport
            .process(move || crate::reference_wire::terminals(data))
            .await
    }
    /// Reads `GET /game_versions`: the current LIVE and PTU version.
    ///
    /// # Errors
    ///
    /// A [`ReadError`] for every answer other than a well-formed `ok` envelope.
    pub async fn game_versions(&self) -> Result<GameVersions, ReadError> {
        let data = self.transport.get("game_versions/", &[], &[]).await?;
        self.transport
            .process(move || wire::game_versions(data))
            .await
    }

    /// Reads `GET /commodities_status`: the status levels of each side.
    ///
    /// # Errors
    ///
    /// A [`ReadError`] for every answer other than a well-formed `ok` envelope.
    pub async fn commodity_status_levels(&self) -> Result<StatusLevels, ReadError> {
        let data = self.transport.get(UEX_STATUS_RESOURCE, &[], &[]).await?;
        self.transport
            .process(move || wire::status_levels(data))
            .await
    }

    /// Reads `GET /commodities_prices?id_terminal=…`: the price rows of one terminal.
    ///
    /// # Errors
    ///
    /// A [`ReadError`] for every answer other than a well-formed `ok` envelope.
    pub async fn price_rows(&self, terminal: TerminalId) -> Result<Vec<PriceRow>, ReadError> {
        let terminal = terminal.0.to_string();
        let data = self
            .transport
            .get("commodities_prices/", &[("id_terminal", &terminal)], &[])
            .await?;
        self.transport.process(move || wire::price_rows(data)).await
    }

    /// Reads `GET /user` with the secret key alone and keeps only the account state.
    ///
    /// The e-mail address and Discord name in the answer are dropped here (O-97).
    ///
    /// # Errors
    ///
    /// A [`ReadError`]; an invalid key is `Rejected` with the code `invalid_secret_key`.
    pub async fn account(&self, key: &SecretKey) -> Result<UexAccount, ReadError> {
        let data = self
            .transport
            .get("user/", &[], &[("secret-key", key.expose())])
            .await?;
        self.transport.process(move || wire::account(data)).await
    }

    /// Reads `GET /data_info` for `username` with `limit=1` to check the app token and the key.
    ///
    /// # Errors
    ///
    /// A [`ReadError`]; a refused token is `Rejected` with `not_allowed` or `access_denied`.
    pub async fn report_access(
        &self,
        token: &AppToken,
        key: &SecretKey,
        username: &str,
    ) -> Result<ReportAccess, ReadError> {
        let bearer = format!("Bearer {}", token.expose());
        let data = self
            .transport
            .get(
                "data_info/",
                &[("username", username), ("limit", "1")],
                &[("authorization", &bearer), ("secret-key", key.expose())],
            )
            .await?;
        self.transport
            .process(move || wire::report_access(&data))
            .await
    }
}

pub use crate::response_processing::{
    ProcessingUnavailable, ResponseExecutor, ResponseProcessor, ResponseTask,
};

pub use crate::authenticated_read_gate::AuthenticatedReadGate;
