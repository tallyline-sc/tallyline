// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Ephemeral diagnostics for a single public UEX reference request.

/// The sole base URL used by desktop UEX reads and their disclosure.
pub const UEX_BASE_URL: &str = "https://api.uexcorp.uk/2.0/";

/// The public status vocabulary used for both refreshes and explicit diagnostics.
pub const UEX_STATUS_RESOURCE: &str = "commodities_status/";

/// One explicit connection test, separate from reference freshness and account state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionResult {
    /// The request could not be dispatched or its worker stopped.
    Unavailable,
    /// The request deadline expired before response headers arrived.
    TimedOut,
    /// No HTTP response was available.
    TransportFailure,
    /// The host returned HTTP headers, independently of API success.
    Responded {
        /// Actual HTTP response code.
        http_status: u16,
        /// Masked information about the response body.
        body: ConnectionBody,
    },
}

/// A bounded description without response labels, messages or arbitrary identifiers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionBody {
    /// An ok envelope with matching HTTP code and two valid status vocabularies.
    StatusLevels {
        /// Distinct non-zero buy codes.
        buy: usize,
        /// Distinct non-zero sell codes.
        sell: usize,
    },
    /// A reported API failure.
    Rejected(ApiStatus),
    /// An absent or contradictory envelope or an invalid status vocabulary.
    Invalid(ApiStatus),
    /// The response could not be decoded as JSON.
    NonJson {
        /// Validated bounded Cloudflare request identifier.
        cf_ray: Option<String>,
    },
    /// The body exceeded the reader's configured byte limit.
    TooLarge,
    /// Reading or processing the body failed.
    Interrupted,
    /// The response requested a redirect and its destination was ignored.
    Redirect,
}

/// Public API status values admitted to the connection display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiStatus {
    /// The API reported success.
    Ok,
    /// The API reported a generic failure.
    Error,
    /// Service is temporarily unavailable.
    ServiceUnavailable,
    /// The API reported an exhausted daily quota.
    ExceededDailyQuota,
    /// An unrecognised status string was withheld.
    Masked,
    /// A textual status was absent.
    Missing,
}
