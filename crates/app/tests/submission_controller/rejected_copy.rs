// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Committed permanent-refusal Draft publication through the app-owned bridge.

#![cfg(test)]

use super::controller_support;
use super::recovery::RecoveryBackend;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tallyline_app::api::{CpuWorker, CredentialQueue, HttpDriver, SubmissionQueueBridge};
use tallyline_shared_kernel::api::model::{SubmissionMode, Timestamp};
use tallyline_submission::api::model::{
    JobPhase, SubmissionCorrection, SubmissionJob, SubmissionRejection, SubmissionResult,
    UexErrorCode,
};
use tallyline_ui::api::model::{
    BackgroundEvent, ResolutionQueueAction, SubmissionControl, SubmissionFeedback, SubmissionUpdate,
};

fn attach(
    path: &std::path::Path,
    report: &mut tallyline_reporting::api::model::Report,
    copies: &mut tallyline_adapter_files::api::ManualWorkingCopies,
) {
    use tallyline_adapter_storage::api::SqliteReferenceCache;
    use tallyline_reporting::api::model::{
        AttachmentBinding, AttachmentRegion, AttachmentTime, ImageHash,
    };
    use tallyline_reporting::api::{AttachmentEdit, ReportRepository as _};
    use tallyline_shared_kernel::api::model::ImageRaster;
    use tallyline_workflows::api::WorkingCopyStore as _;
    let expected = report.version();
    let binding = AttachmentBinding::new(
        ImageHash::new([1; 32]),
        AttachmentRegion::new(0, 0, 8, 8).unwrap(),
    );
    report
        .edit_attachment(AttachmentEdit::Select(
            binding,
            AttachmentTime::User(report.observed_at()),
        ))
        .unwrap();
    report
        .edit_attachment(AttachmentEdit::ConfirmPreview(binding))
        .unwrap();
    let raster = ImageRaster::new(8, 8, vec![0xff12_3456; 64]).unwrap();
    let digest = copies.save(report, &raster).unwrap();
    report
        .edit_attachment(AttachmentEdit::BindWorkingCopy(binding, digest))
        .unwrap();
    use tallyline_reference_data::api::ReferenceDataCache as _;
    use tallyline_reference_data::api::model::{CachedReference, EndpointData, GameVersions};
    let mut store = SqliteReferenceCache::open(path).unwrap();
    store
        .replace(&CachedReference::new(
            Timestamp::from_seconds(800),
            EndpointData::GameVersions(GameVersions {
                live: report.game_version().unwrap().to_owned(),
                ptu: None,
            }),
        ))
        .unwrap();
    store.save_draft(report, expected).unwrap();
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_cap_7_r_sub_11_r_ui_16__bridge_publishes_only_committed_copy_and_conflict_failure_feedback_without_resending()
 {
    CpuWorker::start("rejected-copy-publication", verify_bridge)
        .expect("start worker")
        .finish()
        .expect("finish worker");
}

fn verify_bridge() {
    let posts = Arc::new(AtomicUsize::new(0));
    let recorded = Arc::clone(&posts);
    let (driver, client) = HttpDriver::start(move || {
        Ok::<_, ()>(RecoveryBackend {
            posts: recorded,
            result: SubmissionResult::Rejected(SubmissionRejection::new(
                UexErrorCode::new("opaque_refusal".to_owned()).unwrap(),
                SubmissionCorrection::ReviewClient,
            )),
        })
    })
    .unwrap();
    let controller_support::Fixture {
        mut controller,
        application,
        report,
        path,
    } = controller_support::fixture_with_copies(
        client,
        SubmissionMode::Production,
        "rejected-copy-publication",
        super::support::Fixed,
        Some(attach),
    )
    .unwrap();
    controller
        .release_manual(
            report.id(),
            report.version(),
            SubmissionMode::Production,
            &application,
        )
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while controller.jobs()[0].phase() != JobPhase::Rejected {
        controller.tick(&application, None).unwrap();
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    let original = controller.jobs()[0].clone();
    let (commands, incoming) = std::sync::mpsc::sync_channel(1);
    let (outgoing, events) = std::sync::mpsc::sync_channel(8);
    let mut bridge = SubmissionQueueBridge::new(controller, incoming, outgoing, || {});

    let mut cycle = |at, expected: Option<u64>| {
        if let Some(expected) = expected {
            commands
                .send(SubmissionControl::Resolve {
                    id: original.id(),
                    expected,
                    action: ResolutionQueueAction::DuplicateAsDraft,
                })
                .unwrap();
        }
        bridge
            .poll(&application, None, Timestamp::from_seconds(at))
            .unwrap();
        events.try_iter().find_map(|event| {
            let BackgroundEvent::SubmissionUpdated(update) = event else {
                return None;
            };
            (update.completed == expected.is_some()).then_some(*update)
        })
    };
    let initial = cycle(1000, None).expect("initial queue");
    assert_eq!(
        initial.copy_sources,
        [(original.id(), original.revision())].into()
    );
    let directory = path.with_extension("crops");
    let file = std::fs::read_dir(&directory)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    verify_evidence(&file, &original, &initial, &mut cycle);
    verify_database(&path, &initial, &mut cycle);
    verify_publication(&path, &original, &mut cycle);
    assert_eq!(posts.load(Ordering::SeqCst), 1);
    bridge
        .poll(&application, None, Timestamp::from_seconds(1160))
        .unwrap();
    assert_eq!(posts.load(Ordering::SeqCst), 1);
    bridge.shutdown(Timestamp::from_seconds(1160)).unwrap();
    drop(bridge);
    driver.finish().unwrap();
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(directory).unwrap();
    std::fs::remove_file(path).unwrap();
}

fn verify_evidence(
    file: &std::path::Path,
    original: &SubmissionJob,
    initial: &SubmissionUpdate,
    cycle: &mut impl FnMut(u64, Option<u64>) -> Option<SubmissionUpdate>,
) {
    let pixels = std::fs::read(file).unwrap();
    std::fs::remove_file(file).unwrap();
    let lost = cycle(1000, Some(original.revision())).expect("loss during activation");
    assert_eq!(
        lost.feedback,
        Some(SubmissionFeedback::AttachmentUnavailable)
    );
    assert!(lost.copy_sources.is_empty());
    assert!(lost.reports.is_empty());
    assert_eq!(lost.jobs, vec![original.clone()]);
    let mut altered = pixels.clone();
    *altered.last_mut().unwrap() ^= 1;
    let changed = std::time::UNIX_EPOCH + std::time::Duration::from_secs(800);
    write_at(file, &altered, changed);
    assert!(cycle(1005, None).is_none_or(|update| update.copy_sources.is_empty()));
    write_at(file, &pixels, changed + std::time::Duration::from_secs(10));
    let restored = cycle(1010, None).expect("copy available after recovery");
    assert_eq!(restored.copy_sources, initial.copy_sources);
    std::fs::remove_file(file).unwrap();
    assert!(
        cycle(1015, None)
            .expect("passive loss")
            .copy_sources
            .is_empty()
    );
    std::fs::write(file, &pixels).unwrap();
    assert_eq!(
        cycle(1020, None).expect("restored").copy_sources,
        initial.copy_sources
    );

    let modified = file.metadata().unwrap().modified().unwrap();
    let mut damaged = pixels.clone();
    *damaged.last_mut().unwrap() ^= 1;
    write_at(file, &damaged, modified);
    let expired = cycle(1085, None).expect("revalidate unchanged file stamps");
    assert!(expired.copy_sources.is_empty());
    write_at(file, &pixels, modified);
    assert!(cycle(1090, None).is_none_or(|update| update.copy_sources.is_empty()));
    assert_eq!(
        cycle(1150, None)
            .expect("recheck failed proof")
            .copy_sources,
        initial.copy_sources
    );
}

fn write_at(path: &std::path::Path, pixels: &[u8], modified: std::time::SystemTime) {
    std::fs::write(path, pixels).unwrap();
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

fn verify_database(
    path: &std::path::Path,
    initial: &SubmissionUpdate,
    cycle: &mut impl FnMut(u64, Option<u64>) -> Option<SubmissionUpdate>,
) {
    let store = rusqlite::Connection::open(path).unwrap();
    let payload: String = store
        .query_row("SELECT payload FROM reports", [], |row| row.get(0))
        .unwrap();
    store
        .execute(
            "UPDATE reports SET payload=json_remove(payload,'$.attachment')",
            [],
        )
        .unwrap();
    let missing = cycle(1155, None).expect("mismatched report must disable copying");
    assert!(missing.copy_sources.is_empty());
    store
        .execute("UPDATE reports SET payload=?1", [payload])
        .unwrap();
    assert_eq!(
        cycle(1160, None).expect("consistent report").copy_sources,
        initial.copy_sources
    );
}

fn verify_publication(
    path: &std::path::Path,
    original: &SubmissionJob,
    cycle: &mut impl FnMut(u64, Option<u64>) -> Option<SubmissionUpdate>,
) {
    let mut perform = |expected| cycle(1160, Some(expected)).expect("completed copy command");
    let stale = perform(original.revision() - 1);
    assert_eq!(stale.feedback, Some(SubmissionFeedback::Changed));
    assert!(stale.reports.is_empty());
    assert_eq!(stale.jobs, vec![original.clone()]);
    let fault = rusqlite::Connection::open(path).unwrap();
    fault.execute_batch("CREATE TRIGGER fail_bridge_copy BEFORE INSERT ON domain_outbox WHEN NEW.event_source='submission' BEGIN SELECT RAISE(ABORT,'injected publication rollback'); END;").unwrap();
    let failed = perform(original.revision());
    assert_eq!(failed.feedback, Some(SubmissionFeedback::Unavailable));
    assert!(failed.reports.is_empty());
    assert_eq!(failed.jobs, vec![original.clone()]);
    fault
        .execute_batch("DROP TRIGGER fail_bridge_copy")
        .unwrap();
    drop(fault);
    let committed = perform(original.revision());
    assert_eq!(committed.feedback, None);
    assert_eq!(committed.reports.len(), 1);
    assert!(committed.copy_sources.is_empty());
    let draft = &committed.reports[0];
    assert_ne!(draft.id(), original.request().header().report);
    assert_eq!(
        draft.state(),
        tallyline_reporting::api::model::ReportState::Draft
    );
    assert!(draft.release_binding().is_none());
    assert_eq!(committed.jobs[0].attempts(), original.attempts());
    assert_eq!(committed.jobs[0].request(), original.request());
    assert_eq!(committed.jobs[0].result(), original.result());
    assert_eq!(committed.jobs[0].revision(), original.revision() + 1);
    assert_eq!(committed.jobs[0].resolution_actions().len(), 1);
}
