// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Documented DELETE contracts against synthetic local responses.

use crate::api::{ClientIdentity, ReaderSettings, UexReader};
use serde_json::{Value, json};
use tallyline_shared_kernel::api::{
    Clock,
    model::{RowId, SubmissionMode, Timestamp},
};
use tallyline_submission::api::model::{
    CredentialValues, JobId, LifecycleRefresh, PayloadHash, RowEditability, SubmissionCommand,
    SubmissionJob, SubmissionLifecycle, SubmissionRequest, SubmissionResult,
    UexLifecycleObservation, UexReportStatus, VerifiedUexReport, WithdrawalClaim,
    WithdrawalFailure, WithdrawalOutcome,
};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct CompletionClock;
impl Clock for CompletionClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_seconds(104)
    }
}
fn claim() -> WithdrawalClaim {
    let request = crate::queue_contract_tests::released_request().unwrap();
    let mut header = request.header().clone();
    header.mode = SubmissionMode::Production;
    let request = SubmissionRequest::new(header, request.rows().to_vec()).unwrap();
    let job = SubmissionJob::queued(JobId(1), request)
        .unwrap()
        .apply(SubmissionCommand::Begin {
            at: Timestamp::from_seconds(100),
            payload_hash: PayloadHash::new([1; 32]),
            date_added: Timestamp::from_seconds(100),
        })
        .unwrap()
        .into_state();
    let receipt = VerifiedUexReport::from_lookup_at(
        123,
        job.request().header().terminal,
        job.request().rows()[0].commodity(),
        Timestamp::from_seconds(100),
        job.request(),
        Timestamp::from_seconds(100),
    )
    .unwrap();
    let job = job
        .apply(SubmissionCommand::Complete {
            at: Timestamp::from_seconds(101),
            result: SubmissionResult::ProductionSucceeded(vec![receipt.clone()]),
        })
        .unwrap()
        .into_state();
    let lifecycle = SubmissionLifecycle::try_from_job(&job).unwrap();
    let lifecycle = lifecycle
        .claim(LifecycleRefresh::Manual, Timestamp::from_seconds(102))
        .unwrap()
        .unwrap()
        .observed(&[UexLifecycleObservation::new(
            receipt,
            UexReportStatus::Pending,
            RowEditability::Editable,
            Timestamp::from_seconds(103),
        )])
        .unwrap();
    WithdrawalClaim::try_new(1, &lifecycle, RowId(1), Timestamp::from_seconds(104)).unwrap()
}
impl tallyline_submission::api::SubmissionClock for CompletionClock {
    fn monotonic(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }
}

async fn endpoint(response: ResponseTemplate) -> (MockServer, UexReader, CredentialValues) {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/2.0/data_remove/id/123/"))
        .and(header("authorization", "Bearer dummy-token"))
        .and(header("secret-key", "dummy-key"))
        .and(header("x-client-version", "1.2.3"))
        .respond_with(response)
        .expect(1)
        .mount(&server)
        .await;
    let settings = ReaderSettings::for_test_server(
        &format!("{}/2.0/", server.uri()),
        ClientIdentity::new("tallyline-test", "1.2.3"),
    )
    .unwrap()
    .with_expert_host_confirmation();
    let reader = UexReader::new_with_server_time(
        &settings,
        crate::api::model::ServerTimeTracker::new(std::sync::Arc::new(CompletionClock)),
    )
    .unwrap();
    let values =
        CredentialValues::new("dummy-key".to_owned(), Some("dummy-token".to_owned())).unwrap();
    (server, reader, values)
}
async fn remove(body: Value, status: u16) -> Result<WithdrawalOutcome, WithdrawalFailure> {
    remove_with(ResponseTemplate::new(status).set_body_json(body)).await
}

async fn remove_with(response: ResponseTemplate) -> Result<WithdrawalOutcome, WithdrawalFailure> {
    let (server, reader, values) = endpoint(response).await;
    let result = reader
        .withdraw_row(claim(), &values, None)
        .await
        .map(|response| response.complete(&CompletionClock).outcome().clone());
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].url.query().is_none());
    assert!(requests[0].body.is_empty());
    server.verify().await;
    result
}
#[tokio::test]
async fn daily_quota_holds_the_next_removal_and_preserves_the_server_reset() {
    let (server, reader, values) = endpoint(
        ResponseTemplate::new(429)
            .insert_header("date", "Thu, 01 Jan 1970 00:16:40 GMT")
            .set_body_json(json!({"status":"exceeded_daily_quota","data":{"reset":1010}})),
    )
    .await;
    assert!(matches!(
        reader.withdraw_row(claim(), &values, None).await,
        Err(WithdrawalFailure::DailyQuota)
    ));
    assert!(matches!(
        reader.withdraw_row(claim(), &values, None).await,
        Err(WithdrawalFailure::Unavailable)
    ));
    let evidence = reader.take_quota_observations();
    assert_eq!(evidence.len(), 1);
    let reset = evidence[0].reset().unwrap();
    assert_eq!(reset.observed_at(), Some(Timestamp::from_seconds(1000)));
    assert_eq!(reset.usable_reset(), Some(Timestamp::from_seconds(1010)));
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
    server.verify().await;
}

#[tokio::test]
async fn matching_documented_removal_is_the_only_positive_clearance() {
    assert_eq!(
        remove(
            json!({"status":"ok","data":{"id":123,"type":"commodity","date_removed":104}}),
            200
        )
        .await,
        Ok(WithdrawalOutcome::Succeeded(Timestamp::from_seconds(104)))
    );
    for data in [
        json!({"id":124,"type":"commodity","date_removed":104}),
        json!({"id":123,"type":"fuel","date_removed":104}),
        json!({"id":123,"type":"vehicle_rent","date_removed":104}),
        json!({"id":123,"type":"commodity","date_removed":99}),
        json!({"id":123,"type":"commodity"}),
        json!([]),
    ] {
        assert_eq!(
            remove(json!({"status":"ok","data":data}), 200).await,
            Err(WithdrawalFailure::InvalidResponse)
        );
    }
    assert_eq!(
        remove(
            json!({"status":"ok","data":{"id":123,"type":"commodity","date_removed":104}}),
            503
        )
        .await,
        Err(WithdrawalFailure::Uncertain)
    );
}
#[tokio::test]
async fn only_html_not_found_indicates_an_endpoint_change() {
    for (body, expected) in [
        (
            "<!doctype html><html></html>",
            WithdrawalFailure::ApiChanged,
        ),
        (" <HTML lang='en'>Missing", WithdrawalFailure::ApiChanged),
        ("<html", WithdrawalFailure::InvalidResponse),
        ("", WithdrawalFailure::InvalidResponse),
    ] {
        assert_eq!(
            remove_with(ResponseTemplate::new(404).set_body_string(body)).await,
            Err(expected)
        );
    }
    assert_eq!(
        remove_with(ResponseTemplate::new(503).set_body_string("<html>Unavailable")).await,
        Err(WithdrawalFailure::InvalidResponse)
    );
}

#[tokio::test]
async fn documented_negative_answers_do_not_prove_removal() {
    for (code, expected) in [
        ("report_not_found", WithdrawalFailure::NotFound),
        ("report_consolidated", WithdrawalFailure::Consolidated),
        ("exceeded_daily_quota", WithdrawalFailure::DailyQuota),
        ("requests_limit_reached", WithdrawalFailure::RateLimited),
        ("access_denied", WithdrawalFailure::AppToken),
        ("not_allowed", WithdrawalFailure::AppToken),
        ("no_api_found", WithdrawalFailure::AppToken),
        ("invalid_secret_key", WithdrawalFailure::CheckAccount),
        ("user_disabled", WithdrawalFailure::CheckAccount),
        ("upgrade_required", WithdrawalFailure::UpdateRequired(None)),
        ("type_not_available", WithdrawalFailure::AcceptanceClosed),
        ("unknown", WithdrawalFailure::Uncertain),
    ] {
        assert_eq!(
            remove(json!({"status":code,"data":null}), 400).await,
            Err(expected)
        );
    }
    for (status, expected) in [
        (401, WithdrawalFailure::CheckAccount),
        (403, WithdrawalFailure::CheckAccount),
        (429, WithdrawalFailure::RateLimited),
    ] {
        assert_eq!(
            remove_with(ResponseTemplate::new(status).set_body_string("<html>refused")).await,
            Err(expected)
        );
    }
}

#[tokio::test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
async fn r_api_4_r_sub_11_r_sub_12__a_key_refusal_checks_only_the_secret_for_the_original_account()
{
    use crate::api::SecretKey;
    use tallyline_submission::api::model::SubmissionPauseReason;

    let healthy = json!({
        "status": "ok",
        "data": {
            "username": "dummy-runner",
            "is_datarunner": 1,
            "is_datarunner_banned": 0,
            "is_staff": 0
        }
    });
    let mut banned = healthy.clone();
    banned["data"]["is_datarunner_banned"] = json!(1);
    for (status, account, body, expected) in [
        (
            200,
            "dummy-runner",
            healthy.clone(),
            SubmissionPauseReason::KeyChecked,
        ),
        (
            200,
            "other-runner",
            healthy.clone(),
            SubmissionPauseReason::Reauthenticate,
        ),
        (
            200,
            "dummy-runner",
            banned,
            SubmissionPauseReason::Reauthenticate,
        ),
        (
            400,
            "dummy-runner",
            json!({"status":"user_disabled"}),
            SubmissionPauseReason::Reauthenticate,
        ),
        (
            403,
            "dummy-runner",
            json!({"status":"invalid_secret_key"}),
            SubmissionPauseReason::Reauthenticate,
        ),
        (
            503,
            "dummy-runner",
            healthy,
            SubmissionPauseReason::KeyCheckUnavailable,
        ),
        (
            503,
            "dummy-runner",
            json!({"status":"service_unavailable"}),
            SubmissionPauseReason::KeyCheckUnavailable,
        ),
    ] {
        let (server, reader, values) = endpoint(
            ResponseTemplate::new(403).set_body_json(json!({"status":"invalid_secret_key"})),
        )
        .await;
        Mock::given(method("GET"))
            .and(path("/2.0/user/"))
            .and(header("secret-key", "dummy-key"))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .expect(1)
            .mount(&server)
            .await;
        assert!(matches!(
            reader.withdraw_row(claim(), &values, None).await,
            Err(WithdrawalFailure::CheckAccount)
        ));
        assert_eq!(
            server
                .received_requests()
                .await
                .expect("local server")
                .len(),
            1
        );
        let reason = reader
            .recheck_submission_account(&SecretKey::new(values.secret_key()), account)
            .await;
        assert_eq!(reason, expected, "HTTP {status}");
        let requests = server.received_requests().await.expect("recorded requests");
        assert_eq!(requests.len(), 2);
        let check = &requests[1];
        assert!(!check.headers.contains_key("authorization"));
        assert!(check.url.query().is_none());
        assert!(check.body.is_empty());
    }
}
