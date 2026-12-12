// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Persistence reconstitution rejects ambiguous attempts instead of replaying them.

use tallyline_shared_kernel::api::model::{
    CommodityId, ReportId, RowId, SubmissionMode, TerminalId, Timestamp, TradeSide, UexEnvironment,
};
use tallyline_submission::api::model::{
    JobId, JobPhase, PayloadHash, RefusalRead, StoredSubmissionAttempt, StoredSubmissionJob,
    SubmissionAccountCheck, SubmissionHeader, SubmissionJob, SubmissionPauseReason,
    SubmissionRequest, SubmissionResult, SubmissionRow, UexErrorCode,
};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_11__account_and_receipt_rechecks_follow_the_restored_attempt() {
    let ended = Timestamp::from_seconds(120);
    let sending = queued(SubmissionMode::Production)
        .unwrap()
        .begin(ended, PayloadHash::new([2; 32]))
        .unwrap();
    assert!(sending.refusal_checks().next().is_none());
    let code = UexErrorCode::new("user_not_verified".to_owned()).unwrap();
    let receipt = SubmissionResult::NeedsOutcomeCheck {
        code: code.clone(),
        http_status: 403,
    };
    let refused = sending
        .complete(
            SubmissionResult::AccountRefusal {
                code: Some(code),
                http_status: 403,
                reason: SubmissionPauseReason::KeyCheckUnavailable,
                check: SubmissionAccountCheck::Pending,
                outcome: Box::new(receipt.clone()),
            },
            ended,
        )
        .unwrap();
    let restored = SubmissionJob::reconstitute(stored(&refused)).unwrap();
    assert!(restored.refusal_check(RefusalRead::Receipt).is_none());
    let account = restored.refusal_checks().next().unwrap();
    assert_eq!(account.kind(), RefusalRead::Account);
    assert!(account.due(ended, None));
    let unavailable = restored
        .resolve_account_check(SubmissionPauseReason::KeyCheckUnavailable)
        .unwrap();
    let mut reads = unavailable.refusal_checks();
    let safety = reads.next().unwrap();
    let fallback = reads.next().unwrap();
    assert_eq!(fallback.kind(), RefusalRead::Account);
    assert!(!fallback.due(Timestamp::from_seconds(1019), Some(ended)));
    assert!(fallback.due(Timestamp::from_seconds(1020), Some(ended)));
    assert!(reads.next().is_none());
    assert_eq!(safety.kind(), RefusalRead::Receipt);
    assert!(safety.due(ended, None));
    let retry = unavailable
        .resolve_outcome_check(SubmissionResult::Paused(
            SubmissionPauseReason::KeyCheckUnavailable,
        ))
        .unwrap();
    let resumed = retry.refusal_checks().next().unwrap();
    assert_eq!(resumed.kind(), RefusalRead::Account);
    let previous = Timestamp::from_seconds(140);
    assert!(!resumed.due(Timestamp::from_seconds(1039), Some(previous)));
    assert!(resumed.due(Timestamp::from_seconds(1040), Some(previous)));
    let limit = Timestamp::from_seconds(u64::MAX);
    assert!(!resumed.due(limit, Some(limit)));
    let plain = sending
        .complete(receipt, ended)
        .unwrap()
        .refusal_check(RefusalRead::Receipt)
        .unwrap();
    assert_eq!(plain.kind(), RefusalRead::Receipt);
    assert!(!plain.due(Timestamp::from_seconds(1019), None));
    assert!(plain.due(Timestamp::from_seconds(1020), None));
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_9_r_sub_11__selection_anchors_account_rechecks_and_acknowledgement_on_either_side() {
    use tallyline_submission::api::model::{
        ReceiptDecision, RowFailureSource, SubmissionResolutionAction, VerifiedUexReport,
    };

    let at = Timestamp::from_seconds(120);
    let code = UexErrorCode::new("user_not_verified".to_owned()).unwrap();
    let partial = SubmissionResult::PartialError {
        code: code.clone(),
        row: None,
        source: RowFailureSource::Unmapped,
        receipts: Vec::new(),
    };
    for rechecked in [false, true] {
        let outcome = if rechecked {
            SubmissionResult::NeedsOutcomeCheck {
                code: code.clone(),
                http_status: 403,
            }
        } else {
            partial.clone()
        };
        let refused = self::queued(SubmissionMode::Production)
            .unwrap()
            .begin(at, PayloadHash::new([2; 32]))
            .unwrap()
            .complete(
                SubmissionResult::AccountRefusal {
                    code: Some(code.clone()),
                    http_status: 403,
                    reason: SubmissionPauseReason::KeyCheckUnavailable,
                    check: SubmissionAccountCheck::Pending,
                    outcome: Box::new(outcome),
                },
                at,
            )
            .unwrap();
        let unavailable = refused
            .resolve_account_check(SubmissionPauseReason::KeyCheckUnavailable)
            .unwrap();
        let origin = if rechecked {
            for (reason, check) in [
                (
                    SubmissionPauseReason::KeyChecked,
                    SubmissionPauseReason::KeyCheckUnavailable,
                ),
                (
                    SubmissionPauseReason::KeyCheckUnavailable,
                    SubmissionPauseReason::KeyChecked,
                ),
            ] {
                let forged = SubmissionResult::AccountRefusal {
                    code: Some(code.clone()),
                    http_status: 403,
                    reason,
                    check: SubmissionAccountCheck::Completed(check),
                    outcome: Box::new(partial.clone()),
                };
                assert!(
                    unavailable.resolve_outcome_check(forged).is_err(),
                    "a receipt cannot establish a different account action"
                );
            }
            unavailable.resolve_outcome_check(partial.clone()).unwrap()
        } else {
            unavailable
        };
        let decided = origin
            .resolve_delivery(SubmissionResolutionAction::RowDecision {
                row: RowId(2),
                decision: ReceiptDecision::NotReceived,
                at,
            })
            .unwrap();
        let checked = decided
            .resolve_account_check(SubmissionPauseReason::KeyChecked)
            .unwrap();
        let acknowledged = checked.retry().unwrap();
        for start in [&decided, &checked, &acknowledged] {
            let mut job = start
                .resolve_delivery(SubmissionResolutionAction::SelectionDuplicated {
                    report: ReportId(8),
                    source_revision: start.revision(),
                    rows: vec![RowId(2)],
                    at,
                })
                .unwrap();
            if start == &decided {
                job = job
                    .resolve_account_check(SubmissionPauseReason::KeyChecked)
                    .unwrap();
            }
            if start != &acknowledged {
                job = job.retry().unwrap();
            }
            let proof = VerifiedUexReport::from_lookup_at(
                718,
                TerminalId(89),
                CommodityId(7),
                Timestamp::from_seconds(100),
                job.request(),
                Timestamp::from_seconds(100),
            )
            .unwrap();
            let proved = job
                .resolve_delivery(SubmissionResolutionAction::Verified {
                    receipts: vec![proof],
                    at,
                })
                .unwrap();
            assert_eq!(
                SubmissionJob::reconstitute(self::stored(&proved)).as_ref(),
                Ok(&proved)
            );
            let mut inconsistent = self::stored(&proved);
            let final_check = inconsistent
                .attempts
                .last_mut()
                .and_then(|attempt| attempt.account_checks.as_mut())
                .and_then(|checks| checks.last_mut())
                .expect("recorded account check");
            *final_check = SubmissionPauseReason::Reauthenticate;
            assert!(
                SubmissionJob::reconstitute(inconsistent).is_err(),
                "receipt evidence cannot override account history"
            );
            for invalid in [0, proved.revision(), u64::MAX] {
                let mut history = self::stored(&proved);
                if let SubmissionResolutionAction::SelectionDuplicated {
                    source_revision, ..
                } = history
                    .resolution_actions
                    .get_mut(1)
                    .expect("stored selection")
                {
                    *source_revision = invalid;
                }
                assert!(SubmissionJob::reconstitute(history).is_err());
            }
        }
    }
}

fn queued(mode: SubmissionMode) -> Option<SubmissionJob> {
    SubmissionJob::queued(
        JobId(7),
        SubmissionRequest::new(
            SubmissionHeader {
                report: ReportId(4),
                report_version: 3,
                account: "test-account".to_owned(),
                mode,
                terminal: TerminalId(89),
                side: TradeSide::Sell,
                environment: UexEnvironment::Live,
                game_version: "4.10.2".to_owned(),
                faction_affinity: None,
                observed_at: Timestamp::from_seconds(100),
            },
            vec![
                SubmissionRow::new(
                    RowId(2),
                    CommodityId(7),
                    "120".parse().ok()?,
                    "0".parse().ok()?,
                    1,
                )
                .ok()?,
            ],
        )
        .ok()?,
    )
    .ok()
}
fn stored(job: &SubmissionJob) -> StoredSubmissionJob {
    StoredSubmissionJob {
        resolution_actions: job.resolution_actions().to_vec(),
        id: job.id(),
        revision: job.revision(),
        request: job.request().clone(),
        phase: job.phase(),
        result: job.result().cloned(),
        review_reason: job.review_reason(),
        service_pause_acknowledged: job.service_pause_acknowledged(),
        client_update: job.client_update(),
        attempts: job
            .attempts()
            .iter()
            .map(|attempt| StoredSubmissionAttempt {
                started_at: attempt.started_at(),
                rows: attempt.rows(),
                payload_hash: attempt.payload_hash(),
                date_added: attempt.date_added(),
                ended_at: attempt.ended_at(),
                outcome: attempt.outcome(),
                receipt_checked: attempt.receipt_checked(),
                account_checks: Some(attempt.account_checks().to_vec()),
                account_evidence: attempt.account_evidence().cloned(),
                client_update: attempt.client_update(),
            })
            .collect(),
    }
}
#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_9__reconstituted_jobs_preserve_fixed_snapshots_and_interrupted_sending_stays_closed() {
    let queued = queued(SubmissionMode::DryRun).unwrap();
    let sending = queued
        .begin_prepared(
            Timestamp::from_seconds(110),
            PayloadHash::new([8; 32]),
            Timestamp::from_seconds(95),
        )
        .unwrap();
    let unknown = sending.recover(Timestamp::from_seconds(120)).unwrap();
    let success = sending
        .complete(
            SubmissionResult::DryRunSucceeded,
            Timestamp::from_seconds(120),
        )
        .unwrap();
    for job in [
        queued.clone(),
        queued.cancel().unwrap(),
        queued
            .return_for_review(
                tallyline_submission::api::model::SendReturnReason::GameVersionChanged,
            )
            .unwrap(),
        queued.recover(Timestamp::from_seconds(120)).unwrap(),
        sending.clone(),
        unknown.clone(),
        success,
    ] {
        assert_eq!(SubmissionJob::reconstitute(stored(&job)).unwrap(), job);
    }
    let restored = SubmissionJob::reconstitute(stored(&sending)).unwrap();
    assert_eq!(
        restored.recover(Timestamp::from_seconds(120)).unwrap(),
        unknown
    );
    assert!(restored.cancel().is_err());
    let safe_code =
        tallyline_submission::api::model::UexErrorCode::new("Future_Code".to_owned()).unwrap();
    let pending = sending
        .complete(
            SubmissionResult::AccountRefusal {
                check: tallyline_submission::api::model::SubmissionAccountCheck::NotRequired,
                code: Some(safe_code.clone()),
                http_status: 403,
                reason: SubmissionPauseReason::KeyCheckUnavailable,
                outcome: Box::new(SubmissionResult::NeedsOutcomeCheck {
                    code: safe_code,
                    http_status: 403,
                }),
            },
            Timestamp::from_seconds(120),
        )
        .unwrap();
    assert_eq!(
        SubmissionJob::reconstitute(stored(&pending)).unwrap(),
        pending
    );
    let mut corrupt_account = stored(&pending);
    if let Some(SubmissionResult::AccountRefusal { code, .. }) = &mut corrupt_account.result {
        *code = tallyline_submission::api::model::UexErrorCode::new("future-code".to_owned());
    }
    assert!(
        SubmissionJob::reconstitute(corrupt_account).is_err(),
        "contradictory account and receipt provenance must be rejected"
    );
    let account_retry = sending
        .complete(
            SubmissionResult::AccountRefusal {
                check: tallyline_submission::api::model::SubmissionAccountCheck::NotRequired,
                code: Some(
                    tallyline_submission::api::model::UexErrorCode::new("Future_Code".to_owned())
                        .unwrap(),
                ),
                http_status: 403,
                reason: SubmissionPauseReason::KeyChecked,
                outcome: Box::new(SubmissionResult::Paused(SubmissionPauseReason::KeyChecked)),
            },
            Timestamp::from_seconds(120),
        )
        .unwrap()
        .retry()
        .unwrap();
    assert!(
        format!("{:?}", account_retry.attempts()).contains("Future_Code"),
        "an allowed retry must retain the original account refusal in its attempt"
    );
    let pending_key = sending
        .complete(
            SubmissionResult::AccountRefusal {
                code: Some(
                    tallyline_submission::api::model::UexErrorCode::new(
                        "invalid_secret_key".to_owned(),
                    )
                    .unwrap(),
                ),
                http_status: 503,
                reason: SubmissionPauseReason::KeyCheckUnavailable,
                check: tallyline_submission::api::model::SubmissionAccountCheck::Pending,
                outcome: Box::new(SubmissionResult::Paused(
                    SubmissionPauseReason::KeyCheckUnavailable,
                )),
            },
            Timestamp::from_seconds(120),
        )
        .unwrap();
    assert!(
        !pending_key.can_retry(),
        "an unfinished account GET must not authorise a POST retry"
    );
    let checked = pending_key
        .resolve_account_check(SubmissionPauseReason::KeyChecked)
        .unwrap();
    assert!(!checked.attempts()[0].receipt_checked());
    assert_eq!(
        checked.attempts()[0]
            .account_evidence()
            .unwrap()
            .origin_revision(),
        Some(3)
    );
    assert_eq!(
        checked.attempts()[0]
            .account_evidence()
            .unwrap()
            .original_action(),
        SubmissionPauseReason::KeyCheckUnavailable
    );
    assert_eq!(
        checked.attempts()[0].account_evidence().unwrap().check(),
        tallyline_submission::api::model::SubmissionAccountCheck::Completed(
            SubmissionPauseReason::KeyChecked
        )
    );
    assert_eq!(
        SubmissionJob::reconstitute(stored(&checked)).unwrap(),
        checked
    );
    let unavailable = pending_key
        .resolve_account_check(SubmissionPauseReason::KeyCheckUnavailable)
        .unwrap();
    let repeated = unavailable
        .resolve_account_check(SubmissionPauseReason::KeyChecked)
        .unwrap();
    for final_job in [
        repeated.clone(),
        repeated.cancel().unwrap(),
        repeated.recover(Timestamp::from_seconds(130)).unwrap(),
        unavailable
            .cancel()
            .unwrap()
            .resolve_account_check(SubmissionPauseReason::KeyChecked)
            .unwrap(),
    ] {
        assert_eq!(
            SubmissionJob::reconstitute(stored(&final_job)).unwrap(),
            final_job
        );
    }
    for actions in [
        vec![],
        vec![SubmissionPauseReason::KeyChecked],
        vec![
            SubmissionPauseReason::KeyCheckUnavailable,
            SubmissionPauseReason::KeyCheckUnavailable,
            SubmissionPauseReason::KeyChecked,
        ],
        vec![
            SubmissionPauseReason::KeyChecked,
            SubmissionPauseReason::Reauthenticate,
        ],
    ] {
        let mut corrupt = stored(&repeated);
        corrupt.attempts[0].account_checks = Some(actions);
        assert!(SubmissionJob::reconstitute(corrupt).is_err());
    }
    let mut legacy = stored(&checked);
    legacy.attempts[0].account_checks = None;
    assert_eq!(SubmissionJob::reconstitute(legacy).unwrap(), checked);
    let retried = checked.retry().unwrap();
    assert_eq!(
        SubmissionJob::reconstitute(stored(&retried)).unwrap(),
        retried
    );
    assert!(format!("{:?}", retried.attempts()).contains("invalid_secret_key"));
    let acknowledged = pending.retry().unwrap();
    let settled = acknowledged
        .resolve_outcome_check(SubmissionResult::Paused(
            SubmissionPauseReason::KeyCheckUnavailable,
        ))
        .unwrap();
    assert!(
        !settled.can_retry(),
        "queue-only acknowledgement must never become origin POST authority after a later receipt result"
    );
    assert_eq!(
        SubmissionJob::reconstitute(stored(&settled)).unwrap(),
        settled
    );
    let snapshot = stored(&sending);
    let mut corrupt = snapshot.clone();
    corrupt.phase = JobPhase::Queued;
    assert!(SubmissionJob::reconstitute(corrupt).is_err());
    let mut corrupt = snapshot.clone();
    corrupt.revision = 1;
    assert!(SubmissionJob::reconstitute(corrupt).is_err());
    let mut corrupt = snapshot.clone();
    corrupt.attempts[0].rows = 2;
    assert!(SubmissionJob::reconstitute(corrupt).is_err());
    let mut corrupt = snapshot.clone();
    corrupt.attempts[0].date_added = Timestamp::from_seconds(101);
    assert!(SubmissionJob::reconstitute(corrupt).is_err());
    let mut corrupt = snapshot;
    corrupt.attempts[0].ended_at = Some(Timestamp::from_seconds(120));
    assert!(SubmissionJob::reconstitute(corrupt).is_err());
}
