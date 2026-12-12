// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A withdrawal clears exactly one contribution to the durable cooldown split.

use super::{Clock, three_rows, withdrawal_origin};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::SubmissionSchedule;
use tallyline_submission::api::model::{
    CooldownPartition, PayloadHash, SubmissionCommand, SubmissionJob, SubmissionRepositoryError,
    WithdrawalResponse, WithdrawalSelection,
};
use tallyline_workflows::api::{
    CooldownSplitStore, ManualReleaseStore, SubmissionQueueStore, SubmissionWithdrawalStore,
};

fn preview(
    store: &mut SqliteReferenceCache,
    queued: &SubmissionJob,
    now: Timestamp,
) -> CooldownPartition {
    SubmissionSchedule::cooldown_partition_with_clearances(
        queued,
        &store.queue_jobs().expect("display the queue"),
        &store.withdrawal_clearances().expect("read clearances"),
        now,
    )
    .expect("preview the mixed split")
}

fn withdraw(origin: &mut withdrawal_origin::Origin, index: usize, at: Timestamp) {
    let receipt = &origin.receipts[index];
    let withdrawal_revision = origin
        .store
        .load_withdrawal(origin.job.id())
        .expect("read the previous removal")
        .map(|ledger| ledger.revision());
    let claim = origin
        .store
        .claim_withdrawal(
            &origin.job,
            WithdrawalSelection {
                row: receipt.row(),
                lifecycle_revision: origin.lifecycle.revision(),
                withdrawal_revision,
            },
            at,
        )
        .expect("claim the selected row");
    let removed = WithdrawalResponse::try_removed(claim, receipt.id(), at)
        .expect("match the removal to its receipt")
        .complete(&Clock(at));
    origin
        .store
        .commit_withdrawal(&removed)
        .expect("commit the removal");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_nf_11__mixed_split_rechecks_each_committed_removal_after_restart() {
    use tallyline_submission::api::SubmissionJobRepository;

    let directory = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
    let path = directory.path().join("withdrawal-split.db");
    let mut origin = withdrawal_origin::accepted(&path);
    withdraw(&mut origin, 1, Timestamp::from_seconds(1006));
    drop(origin);

    let (mut store, gate) = three_rows::gate(&path).unwrap();
    let release = store.release_manual(&gate).unwrap();
    let queued = release.job();
    let now = Timestamp::from_seconds(1010);
    let displayed = preview(&mut store, queued, now);
    let split = store
        .split_cooldown(queued.id(), queued.revision(), &displayed, now)
        .expect("only the second row has a confirmed removal");
    let rows = queued.request().rows();
    assert_eq!(
        split.ready().job().request().rows(),
        std::slice::from_ref(&rows[1])
    );
    assert_eq!(
        split.cooling().job().request().rows(),
        &[rows[0].clone(), rows[2].clone()]
    );
    drop(store);

    let mut store = SqliteReferenceCache::open(&path).unwrap();
    for (part, ready) in [(split.cooling(), false), (split.ready(), true)] {
        let begin = part
            .job()
            .apply(SubmissionCommand::Begin {
                at: Timestamp::from_seconds(1011),
                payload_hash: PayloadHash::new([2; 32]),
                date_added: part.job().request().header().observed_at,
            })
            .unwrap();
        assert_eq!(store.save(&begin).is_ok(), ready);
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_nf_11__a_second_removal_requires_a_fresh_split_preview() {
    use tallyline_workflows::api::EventOutbox;

    let directory = tempfile::tempdir_in(std::env::temp_dir()).expect("isolated queue");
    let path = directory.path().join("split-preview.db");
    let mut origin = withdrawal_origin::accepted(&path);
    withdraw(&mut origin, 1, Timestamp::from_seconds(1006));
    let (mut store, gate) = three_rows::gate(&path).expect("open a second connection");
    let release = store.release_manual(&gate).expect("queue all three rows");
    let queued = release.job();
    let rows = queued.request().rows();
    let displayed = preview(&mut store, queued, Timestamp::from_seconds(1007));
    assert_eq!(displayed.ready_rows(), &[rows[1].id()]);

    withdraw(&mut origin, 0, Timestamp::from_seconds(1008));
    let jobs = store.queue_jobs().expect("read the unchanged queue");
    let events = store.pending_events().expect("read the removal events");
    let now = Timestamp::from_seconds(1010);
    assert_eq!(
        store
            .split_cooldown(queued.id(), queued.revision(), &displayed, now)
            .err(),
        Some(SubmissionRepositoryError::Conflict),
        "the first row was not included in the confirmed ready group"
    );
    assert_eq!(store.queue_jobs().expect("check original jobs"), jobs);
    assert_eq!(store.pending_events().expect("check outbox"), events);

    let refreshed = preview(&mut store, queued, now);
    assert_eq!(refreshed.ready_rows(), &[rows[0].id(), rows[1].id()]);
    let split = store
        .split_cooldown(queued.id(), queued.revision(), &refreshed, now)
        .expect("confirm the refreshed groups");
    assert_eq!(split.ready().job().request().rows(), &rows[..2]);
    assert_eq!(split.cooling().job().request().rows(), &rows[2..]);
}
