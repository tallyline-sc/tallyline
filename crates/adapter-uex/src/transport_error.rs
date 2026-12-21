// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Typed failures shared by the UEX transport and response decoders.

/// Why building a [`UexReader`](crate::api::UexReader) failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// The TLS configuration with the `aws-lc-rs` provider and the platform verifier failed.
    Tls(String),
    /// The HTTP client could not be built.
    Client(String),
}

/// Why a read call failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// UEX answered with an error envelope; `code` is its `status` string.
    Rejected {
        /// The HTTP status of the answer.
        http_status: u16,
        /// The UEX code from the envelope's `status`, such as `invalid_secret_key`.
        code: String,
        /// The envelope's `message`, empty when UEX sent none.
        message: String,
        /// Structured error details such as `data.row` or `data.report`.
        data: Option<RejectedData>,
    },
    /// The answer was not JSON, for example the HTML page of an unknown resource.
    NotJson {
        /// The HTTP status of the answer.
        http_status: u16,
        /// A bounded validated Cloudflare Ray identifier, without response body content.
        cf_ray: Option<String>,
    },
    /// UEX answered with a redirect, which is never followed (R-API-3).
    Redirect {
        /// The HTTP status of the answer.
        http_status: u16,
    },
    /// The answer was JSON but not of the documented shape or out of the documented range.
    Malformed {
        /// What did not match, without any response content.
        detail: String,
    },
    /// The response body exceeded the configured cap (R-API-5).
    BodyTooLarge {
        /// The cap in bytes.
        limit: usize,
    },
    /// The request failed before an answer was read: connection, TLS or timeout.
    Transport(String),
}

/// Sanitised structured fields returned with a rejected UEX request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RejectedData {
    /// The supplied Unix-second app-token quota reset.
    QuotaReset {
        /// The raw unsigned Unix-second reset.
        reset: u64,
        /// The independently parsed Date header of this response.
        observed_at: Option<tallyline_shared_kernel::api::model::Timestamp>,
    },
    /// Zero-based index of the `prices[]` row that failed validation.
    Row(usize),
    /// Report identity attached to a row refusal.
    Report {
        /// UEX terminal ID.
        id_terminal: u64,
        /// UEX commodity ID.
        id_commodity: u64,
    },
    /// Conflicting row or receipt fields prevent a unique failure position.
    AmbiguousPosition,
    /// UEX returned structured data outside the shapes currently modelled here.
    Other,
}

impl ReadError {
    /// Maps only the documented actual submission answer to account screenshot evidence.
    /// GET user data and all other failures establish no screenshot policy.
    #[must_use]
    pub fn screenshot_requirement(
        &self,
    ) -> Option<tallyline_submission::api::model::ScreenshotRequirement> {
        match self {
            Self::Rejected { code, .. } if code == "screenshot_required" => {
                Some(tallyline_submission::api::model::ScreenshotRequirement::Required)
            }
            Self::Rejected { .. }
            | Self::NotJson { .. }
            | Self::Redirect { .. }
            | Self::Malformed { .. }
            | Self::BodyTooLarge { .. }
            | Self::Transport(_) => None,
        }
    }
}
