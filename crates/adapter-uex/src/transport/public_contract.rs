// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed credential-free GET routes for public checks.

use tallyline_reference_data::api::model::{ConnectionBody, ConnectionResult};

use crate::api::ReadError;
use crate::api::model::PublicContractEndpoint;

use super::{CappedResponse, Transport, transport_error};

impl Transport {
    pub(crate) async fn public_contract_response(
        &self,
        endpoint: PublicContractEndpoint,
    ) -> Result<CappedResponse, ReadError> {
        let request = self.public_request(endpoint)?;
        let response = request.send().await.map_err(transport_error)?;
        self.read_capped_response(response, &[]).await
    }

    fn public_request(
        &self,
        endpoint: PublicContractEndpoint,
    ) -> Result<reqwest::RequestBuilder, ReadError> {
        let mut url = self.request_url(endpoint.resource())?;
        if !endpoint.query().is_empty() {
            url.query_pairs_mut().extend_pairs(endpoint.query());
        }
        Ok(self.client.get(url))
    }

    pub(crate) async fn test_connection(&self) -> ConnectionResult {
        let Ok(request) = self.public_request(PublicContractEndpoint::CommoditiesStatus) else {
            return ConnectionResult::Unavailable;
        };
        let response = match request.send().await {
            Ok(response) => response,
            Err(error) if error.is_timeout() => return ConnectionResult::TimedOut,
            Err(_) => return ConnectionResult::TransportFailure,
        };
        let http_status = response.status().as_u16();
        let body = match self.read_bounded_body(response, &[], None).await {
            Ok(response) => self
                .process(move || Ok(crate::public_contract::connection_body(response)))
                .await
                .unwrap_or(ConnectionBody::Interrupted),
            Err(ReadError::Redirect { .. }) => ConnectionBody::Redirect,
            Err(ReadError::BodyTooLarge { .. }) => ConnectionBody::TooLarge,
            Err(_) => ConnectionBody::Interrupted,
        };
        ConnectionResult::Responded { http_status, body }
    }
}
