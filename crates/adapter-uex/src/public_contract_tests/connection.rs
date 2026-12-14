// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local HTTP contracts for the one-shot public connection check.

use crate::api::{ClientIdentity, ReaderSettings, UexReader};
use serde_json::json;
use tallyline_reference_data::api::model::{ApiStatus, ConnectionBody, ConnectionResult};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn r_ui_15__one_public_status_read_has_no_credentials_and_keeps_only_code_counts() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/2.0/commodities_status/"))
        .and(header("user-agent", "tallyline/1.2.3"))
        .and(header("x-client-version", "1.2.3"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status":"ok", "http_code":"200", "message":"withheld",
            "data":{"buy":[{"code":1,"name":"withheld"},{"code":"2"}],"sell":[{"code":5}]}
        })))
        .expect(1)
        .mount(&server)
        .await;
    let settings = ReaderSettings::for_test_server(
        &format!("{}/2.0/", server.uri()),
        ClientIdentity::new("tallyline", "1.2.3"),
    )
    .unwrap();
    let reader = UexReader::new(&settings).unwrap();
    assert!(server.received_requests().await.unwrap().is_empty());
    assert_eq!(
        reader.test_connection().await,
        ConnectionResult::Responded {
            http_status: 200,
            body: ConnectionBody::StatusLevels { buy: 2, sell: 1 },
        }
    );
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    let request = requests.first().unwrap();
    assert!(request.url.query().is_none());
    assert!(request.body.is_empty());
    for name in ["authorization", "cookie", "secret-key", "referer"] {
        assert!(!request.headers.contains_key(name));
    }
}

#[tokio::test]
async fn r_ui_15_r_api_3__http_evidence_survives_refusals_and_incomplete_bodies_without_free_text()
{
    let cases = [
        (
            403,
            ResponseTemplate::new(403)
                .insert_header("cf-ray", "230b030023ae2822-SJC")
                .set_body_string("<html>withheld</html>"),
            ConnectionBody::NonJson { cf_ray: Some("230b030023ae2822-SJC".to_owned()) },
        ),
        (
            503,
            ResponseTemplate::new(503)
                .insert_header("cf-ray", "withheld")
                .set_body_string("withheld"),
            ConnectionBody::NonJson { cf_ray: None },
        ),
        (
            429,
            ResponseTemplate::new(429).set_body_json(json!({
                "status":"exceeded_daily_quota", "message":"withheld"
            })),
            ConnectionBody::Rejected(ApiStatus::ExceededDailyQuota),
        ),
        (
            200,
            ResponseTemplate::new(200).set_body_json(json!({
                "status":"withheld_user_name", "data":{"withheld":"withheld"}
            })),
            ConnectionBody::Rejected(ApiStatus::Masked),
        ),
        (
            200,
            ResponseTemplate::new(200).set_body_json(json!({
                "status":"ok", "http_code":503, "data":{"buy":[{"code":1}],"sell":[{"code":2}]}
            })),
            ConnectionBody::Invalid(ApiStatus::Ok),
        ),
        (
            503,
            ResponseTemplate::new(503).set_body_json(json!({
                "status":"ok", "http_code":503, "data":{"buy":[{"code":1}],"sell":[{"code":2}]}
            })),
            ConnectionBody::Invalid(ApiStatus::Ok),
        ),
        (
            200,
            ResponseTemplate::new(200).set_body_json(json!({
                "status":"ok", "http_code":200, "data":{"buy":[{"code":1},{"code":1}],"sell":[{"code":2}]}
            })),
            ConnectionBody::Invalid(ApiStatus::Ok),
        ),
        (
            200,
            ResponseTemplate::new(200).set_body_json(json!({"message":"withheld"})),
            ConnectionBody::Invalid(ApiStatus::Missing),
        ),
        (
            502,
            ResponseTemplate::new(502).set_body_string("x".repeat(257)),
            ConnectionBody::TooLarge,
        ),
        (
            302,
            ResponseTemplate::new(302).insert_header("location", "/withheld"),
            ConnectionBody::Redirect,
        ),
    ];
    for (http_status, response, body) in cases {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/2.0/commodities_status/"))
            .respond_with(response)
            .expect(1)
            .mount(&server)
            .await;
        let settings = ReaderSettings::for_test_server(
            &format!("{}/2.0/", server.uri()),
            ClientIdentity::new("tallyline", "1.2.3"),
        )
        .unwrap()
        .with_max_body_bytes(256)
        .unwrap();
        let reader = UexReader::new(&settings).unwrap();
        let result = reader.test_connection().await;
        assert_eq!(result, ConnectionResult::Responded { http_status, body });
        assert!(!format!("{result:?}").contains("withheld"));
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }
}
