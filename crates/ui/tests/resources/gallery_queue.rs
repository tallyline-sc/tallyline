// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Synthetic submission histories for the offline gallery and drawn queue tests.

use std::error::Error;
use tallyline_shared_kernel::api::model::{
    CommodityId, ReportId, RowId, SubmissionMode, TerminalId, Timestamp, TradeSide, UexEnvironment,
};
use tallyline_submission::api::model::{
    JobId, LifecycleReadClaim, LifecycleRefresh, PayloadHash, QueueRefusal, ReceiptDecision,
    RowEditability, RowFailureKind, RowFailureSource, SendHoldReason, SubmissionHeader,
    SubmissionHoldReason, SubmissionJob, SubmissionLifecycle, SubmissionRequest,
    SubmissionResolutionAction, SubmissionResult, SubmissionRow, SubmissionWait,
    SubmissionWaitReason, UexErrorCode, UexLifecycleObservation, UexReportStatus,
    VerifiedUexReport,
};
use tallyline_ui::api::model::{SubmissionQueue, WithdrawalSnapshot};

pub(super) fn queued(id: u64, mode: SubmissionMode) -> Option<SubmissionJob> {
    queued_rows(id, mode, &[(RowId(1), CommodityId(7))])
}

fn queued_rows(
    id: u64,
    mode: SubmissionMode,
    identities: &[(RowId, CommodityId)],
) -> Option<SubmissionJob> {
    let header = SubmissionHeader {
        report: ReportId(id.checked_add(100)?),
        report_version: 3,
        account: "test-account".to_owned(),
        mode,
        terminal: TerminalId(89),
        side: TradeSide::Sell,
        environment: UexEnvironment::Live,
        game_version: "4.10.2".to_owned(),
        faction_affinity: None,
        observed_at: Timestamp::from_seconds(100),
    };
    let mut rows = Vec::with_capacity(identities.len());
    for &(row, commodity) in identities {
        rows.push(
            SubmissionRow::new(row, commodity, "120".parse().ok()?, "0".parse().ok()?, 1).ok()?,
        );
    }
    SubmissionJob::queued(JobId(id), SubmissionRequest::new(header, rows).ok()?).ok()
}

fn refused(error: QueueRefusal) -> String {
    format!("Invalid gallery submission transition: {error:?}")
}

/// Shows interrupted work alongside a safe cooldown and an offline reference check.
///
/// # Errors
/// Returns an error if the fixed requests or recovery transitions are refused.
pub fn recovery() -> Result<SubmissionQueue, Box<dyn Error>> {
    let job = |id, commodity| {
        queued_rows(
            id,
            SubmissionMode::Production,
            &[(RowId(1), CommodityId(commodity))],
        )
        .ok_or("invalid recovery request")
    };
    let restart = Timestamp::from_seconds(120);
    let receipt = job(1, 7)?
        .begin(Timestamp::from_seconds(102), PayloadHash::new([1; 32]))
        .map_err(refused)?
        .complete(
            SubmissionResult::NeedsOutcomeCheck {
                code: UexErrorCode::new("unknown_error".to_owned())
                    .ok_or("invalid refusal code")?,
                http_status: 400,
            },
            Timestamp::from_seconds(104),
        )
        .map_err(refused)?
        .recover(restart)
        .map_err(refused)?;
    let interrupted = job(2, 8)?
        .begin(Timestamp::from_seconds(110), PayloadHash::new([2; 32]))
        .map_err(refused)?
        .recover(restart)
        .map_err(refused)?;
    let unsent = job(3, 9)?.recover(restart).map_err(refused)?;
    let cooling = job(4, 10)?
        .begin(Timestamp::from_seconds(130), PayloadHash::new([4; 32]))
        .map_err(refused)?
        .complete(
            SubmissionResult::Held(SubmissionHoldReason::Cooldown),
            Timestamp::from_seconds(135),
        )
        .map_err(refused)?;
    let offline = job(5, 11)?;
    let wait = SubmissionWait {
        job: offline.id(),
        revision: offline.revision(),
        reason: SubmissionWaitReason::Context(SendHoldReason::ReferenceUnavailable),
        next_check: Some(Timestamp::from_seconds(300)),
    };
    let mut queue = SubmissionQueue::default();
    queue.received(vec![receipt, interrupted, unsent, cooling, offline]);
    queue.received_schedule_time(Timestamp::from_seconds(180));
    queue.received_waiting(vec![wait]);
    Ok(queue)
}

pub(super) fn partial_with_result(result: SubmissionResult) -> Option<SubmissionJob> {
    queued_rows(
        89,
        SubmissionMode::Production,
        &[
            (RowId(31), CommodityId(7)),
            (RowId(42), CommodityId(8)),
            (RowId(53), CommodityId(9)),
        ],
    )?
    .begin(Timestamp::from_seconds(110), PayloadHash::new([8; 32]))
    .ok()?
    .complete(result, Timestamp::from_seconds(120))
    .ok()
}

pub(super) fn partial_with_code(code: &str, kind: RowFailureKind) -> Option<SubmissionJob> {
    partial_with_result(SubmissionResult::PartialError {
        code: UexErrorCode::classified(code.to_owned(), kind)?,
        row: Some(1),
        source: RowFailureSource::Index,
        receipts: Vec::new(),
    })
}

pub(super) fn partial_job() -> Option<SubmissionJob> {
    partial_with_code("invalid_status_sell", RowFailureKind::InvalidSellStatus)
}

pub(super) fn resolved_partial() -> Result<SubmissionJob, Box<dyn Error>> {
    Ok(partial_job()
        .ok_or("invalid partial submission")?
        .resolve_delivery(SubmissionResolutionAction::RowDecision {
            row: RowId(31),
            decision: ReceiptDecision::NotReceived,
            at: Timestamp::from_seconds(130),
        })
        .map_err(refused)?)
}

/// Offers the resolved rows for an explicit new-Draft selection.
///
/// # Errors
/// Returns an error if the partial result or row decision is refused.
pub fn partial() -> Result<SubmissionQueue, Box<dyn Error>> {
    let job = resolved_partial()?;
    let source = (job.id(), job.revision());
    let mut queue = SubmissionQueue::default();
    queue.received(vec![job]);
    queue.received_copy_sources([source].into());
    Ok(queue)
}

pub(super) fn editable(id: u64) -> Option<(LifecycleReadClaim, SubmissionLifecycle)> {
    let queued = queued(id, SubmissionMode::Production)?;
    let proof = VerifiedUexReport::from_lookup_at(
        81,
        TerminalId(89),
        CommodityId(7),
        Timestamp::from_seconds(100),
        queued.request(),
        Timestamp::from_seconds(100),
    )
    .ok()?;
    let accepted = queued
        .begin(Timestamp::from_seconds(110), PayloadHash::new([1; 32]))
        .ok()?
        .complete(
            SubmissionResult::ProductionSucceeded(vec![proof.clone()]),
            Timestamp::from_seconds(115),
        )
        .ok()?;
    let claim = SubmissionLifecycle::try_from_job(&accepted)
        .ok()?
        .claim(LifecycleRefresh::Manual, Timestamp::from_seconds(120))
        .ok()??;
    let ledger = claim
        .observed(&[UexLifecycleObservation::new(
            proof,
            UexReportStatus::Pending,
            RowEditability::Editable,
            Timestamp::from_seconds(125),
        )])
        .ok()?;
    Some((claim, ledger))
}

pub(super) fn with_lifecycle(
    ledger: SubmissionLifecycle,
) -> Result<SubmissionQueue, Box<dyn Error>> {
    let job = ledger.source();
    let mut queue = SubmissionQueue::default();
    queue.received(vec![job.clone()]);
    queue.received_schedule_time(Timestamp::from_seconds(180));
    queue.received_lifecycle_account(Some(job.request().header().account.clone()));
    queue.received_withdrawals(WithdrawalSnapshot {
        session: Some(5),
        ..Default::default()
    });
    if !queue.received_lifecycle(ledger) {
        return Err("lifecycle does not match the submission".into());
    }
    Ok(queue)
}

/// Offers a verified editable row to its matching synthetic session.
///
/// # Errors
/// Returns an error if the receipt or lifecycle observation cannot be admitted.
pub fn withdrawal() -> Result<SubmissionQueue, Box<dyn Error>> {
    let (_, ledger) = editable(9).ok_or("invalid editable receipt")?;
    with_lifecycle(ledger)
}
