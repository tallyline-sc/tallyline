// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public three-row accepted production origin with committed editable row evidence.

#![cfg(test)]

use super::three_rows;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_reporting::api::ReportHistoryRepository;
use tallyline_reporting::api::model::{Report, SubmissionGate};
use tallyline_shared_kernel::api::model::{Timestamp, UexReportId};
use tallyline_submission::api::SubmissionJobRepository;
use tallyline_submission::api::model::{
    LifecycleRefresh, PayloadHash, RowEditability, SubmissionCommand, SubmissionJob,
    SubmissionLifecycle, SubmissionResult, UexLifecycleObservation, UexReportStatus,
    VerifiedReceiptMapping, VerifiedUexReport,
};
use tallyline_workflows::api::{
    ManualReleaseStore, ReceiptEnrichmentStore, SubmissionLifecycleStore,
};

pub(super) struct Origin {
    pub store: SqliteReferenceCache,
    pub job: SubmissionJob,
    pub report: Report,
    pub lifecycle: SubmissionLifecycle,
    pub receipts: Vec<VerifiedUexReport>,
}
pub(super) fn accepted(path: &std::path::Path) -> Origin {
    let (store, gate) = three_rows::gate(path).unwrap();
    release_and_accept(store, gate)
}

pub(super) fn release_and_accept(mut store: SqliteReferenceCache, gate: SubmissionGate) -> Origin {
    let released = store.release_manual(&gate).unwrap();
    let sending = released
        .job()
        .apply(SubmissionCommand::Begin {
            at: Timestamp::from_seconds(1000),
            payload_hash: PayloadHash::new([8; 32]),
            date_added: Timestamp::from_seconds(900),
        })
        .unwrap();
    store.save(&sending).unwrap();
    let ids = [123, 124, 125].map(|id| UexReportId::new(id, Timestamp::from_seconds(900)).unwrap());
    let accepted = sending
        .state()
        .apply(SubmissionCommand::Complete {
            at: Timestamp::from_seconds(1001),
            result: SubmissionResult::ProductionAccepted(ids.to_vec()),
        })
        .unwrap();
    store.save(&accepted).unwrap();
    let job = accepted.into_state();
    let receipts: Vec<_> = job
        .request()
        .rows()
        .iter()
        .zip(ids)
        .map(|(row, id)| {
            VerifiedUexReport::from_lookup_at(
                id.id(),
                job.request().header().terminal,
                row.commodity(),
                id.date_added(),
                job.request(),
                Timestamp::from_seconds(900),
            )
            .unwrap()
        })
        .collect();
    let mapping = VerifiedReceiptMapping::new(&job, receipts.clone()).unwrap();
    assert!(store.claim_receipt_enrichment(&job).unwrap());
    store.save_receipt_mapping(&mapping).unwrap();
    let read = store
        .claim_lifecycle_read(
            &job,
            LifecycleRefresh::Manual,
            Timestamp::from_seconds(1002),
        )
        .unwrap()
        .unwrap();
    let observations: Vec<_> = receipts
        .iter()
        .map(|receipt| {
            UexLifecycleObservation::new(
                receipt.clone(),
                UexReportStatus::Pending,
                RowEditability::Editable,
                Timestamp::from_seconds(1003),
            )
        })
        .collect();
    let lifecycle = store.commit_lifecycle_read(&read, &observations).unwrap();
    let report = store
        .retained_report(job.request().header().report)
        .unwrap()
        .unwrap();
    Origin {
        store,
        job,
        report,
        lifecycle,
        receipts,
    }
}
