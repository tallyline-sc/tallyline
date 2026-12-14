// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! UEX endpoint selection, client identity and response limits.

#[cfg(test)]
use std::time::Duration;

/// Warning that must precede explicit confirmation of a credentialled expert host.
pub const EXPERT_HOST_WARNING: &str =
    "Warning: this expert host receives your UEX secret key and app token.";

const DEFAULT_MAX_BODY_BYTES: usize = 16 * 1024 * 1024;
#[cfg(test)]
const LOOPBACK_HOSTS: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

/// The client name and build version sent as `User-Agent` and `X-Client-Version` (R-API-7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientIdentity {
    name: String,
    version: String,
}

impl ClientIdentity {
    /// Creates the identity from the client's name and its build version.
    #[must_use]
    pub fn new(name: &str, version: &str) -> Self {
        Self {
            name: name.to_owned(),
            version: version.to_owned(),
        }
    }

    pub(crate) fn user_agent(&self) -> String {
        format!("{}/{}", self.name, self.version)
    }

    pub(crate) fn version(&self) -> &str {
        &self.version
    }
}

/// The settings of a [`UexReader`](crate::api::UexReader): base URL, identity and response size cap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReaderSettings {
    pub(crate) base_url: reqwest::Url,
    pub(crate) identity: ClientIdentity,
    pub(crate) max_body_bytes: usize,
    pub(crate) expert_host_confirmed: bool,
    #[cfg(test)]
    pub(crate) test_http: bool,
    #[cfg(test)]
    pub(crate) test_submission_timeout: Option<Duration>,
}

impl ReaderSettings {
    /// Creates settings with a 16 MiB response cap, 30 s read and 90 s submission timeouts.
    ///
    /// The base URL ends with a slash, uses `https` and has no user information, query or
    /// fragment (R-API-3). Every request must retain its configured HTTPS origin.
    ///
    /// # Errors
    ///
    /// [`SettingsError::InvalidBaseUrl`] when the URL has no authority, contains user information,
    /// a query or fragment, cannot be parsed or lacks a trailing slash;
    /// [`SettingsError::InsecureScheme`] for any other scheme.
    pub fn new(base_url: &str, identity: ClientIdentity) -> Result<Self, SettingsError> {
        let (_, address) = base_url
            .split_once("://")
            .ok_or(SettingsError::InvalidBaseUrl)?;
        if address
            .split(['/', '\\', '?', '#'])
            .next()
            .is_some_and(|authority| authority.contains('@'))
        {
            return Err(SettingsError::InvalidBaseUrl);
        }
        let parsed = reqwest::Url::parse(base_url).map_err(|_| SettingsError::InvalidBaseUrl)?;
        if !parsed.path().ends_with('/')
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err(SettingsError::InvalidBaseUrl);
        }
        if parsed.scheme() != "https" {
            return Err(SettingsError::InsecureScheme);
        }
        Ok(Self {
            base_url: parsed,
            identity,
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
            expert_host_confirmed: false,
            #[cfg(test)]
            test_http: false,
            #[cfg(test)]
            test_submission_timeout: None,
        })
    }

    #[cfg(test)]
    pub(crate) fn for_test_server(
        base_url: &str,
        identity: ClientIdentity,
    ) -> Result<Self, SettingsError> {
        let parsed = reqwest::Url::parse(base_url).map_err(|_| SettingsError::InvalidBaseUrl)?;
        if !test_loopback(&parsed) {
            return Err(SettingsError::InsecureScheme);
        }
        let mut secure = parsed.clone();
        secure
            .set_scheme("https")
            .map_err(|()| SettingsError::InvalidBaseUrl)?;
        let mut settings = Self::new(secure.as_str(), identity)?;
        settings.base_url = parsed;
        settings.test_http = true;
        Ok(settings)
    }

    #[cfg(test)]
    pub(crate) fn with_test_submission_timeout(mut self, timeout: Duration) -> Self {
        assert!(self.test_http);
        self.test_submission_timeout = Some(timeout);
        self
    }

    pub(crate) fn permits_url(&self, url: &reqwest::Url) -> bool {
        let secure = url.scheme() == "https";
        #[cfg(test)]
        let secure = secure || (self.test_http && test_loopback(url));
        secure
            && url.origin() == self.base_url.origin()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
    }

    /// Permits credentialled requests to this configured expert origin.
    ///
    /// The caller must first display [`EXPERT_HOST_WARNING`] and obtain the user's explicit
    /// confirmation. This is not required for public reference GETs or the primary UEX origin.
    #[must_use]
    pub fn with_expert_host_confirmation(self) -> Self {
        Self {
            expert_host_confirmed: true,
            ..self
        }
    }

    pub(crate) fn credentials_allowed(&self) -> bool {
        self.expert_host_confirmed
            || (self.base_url.scheme() == "https"
                && self.base_url.host_str() == Some("api.uexcorp.uk")
                && self.base_url.port_or_known_default() == Some(443))
    }

    /// Returns these settings with another response body cap in bytes (R-API-5).
    ///
    /// # Errors
    ///
    /// [`SettingsError::ZeroBodyLimit`] when `limit` is zero.
    pub fn with_max_body_bytes(self, limit: usize) -> Result<Self, SettingsError> {
        if limit == 0 {
            return Err(SettingsError::ZeroBodyLimit);
        }
        Ok(Self {
            max_body_bytes: limit,
            ..self
        })
    }
}

#[cfg(test)]
fn test_loopback(url: &reqwest::Url) -> bool {
    url.scheme() == "http"
        && url
            .host_str()
            .is_some_and(|host| LOOPBACK_HOSTS.contains(&host))
}

/// Why [`ReaderSettings`] refused a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsError {
    /// The base URL has invalid authority, user information, query, fragment or trailing slash.
    InvalidBaseUrl,
    /// The base URL does not use `https`.
    InsecureScheme,
    /// The response body cap is zero.
    ZeroBodyLimit,
}
