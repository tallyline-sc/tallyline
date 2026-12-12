// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A withdrawal clears exactly one contribution to the durable cooldown split.

use super::{Clock, three_rows, withdrawal_origin};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::SubmissionJobRepository;
use tallyline_submission::api::model::{
    PayloadHash, SubmissionCommand, WithdrawalResponse, WithdrawalSelection,
};
use tallyline_workflows::api::{CooldownSplitStore, ManualReleaseStore, SubmissionWithdrawalStore};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_nf_11__mixed_split_rechecks_each_committed_removal_after_restart() {
    let directory = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
    let path = directory.path().join("withdrawal-split.db");
    let withdrawal_origin::Origin {
        mut store,
        job,
        lifecycle,
        receipts,
        ..
    } = withdrawal_origin::accepted(&path);
    let receipt = &receipts[1];
    let claim = store
        .claim_withdrawal(
            &job,
            WithdrawalSelection {
                row: receipt.row(),
                lifecycle_revision: lifecycle.revision(),
                withdrawal_revision: None,
            },
            Timestamp::from_seconds(1004),
        )
        .unwrap();
    let removed =
        WithdrawalResponse::try_removed(claim, receipt.id(), Timestamp::from_seconds(1005))
            .unwrap()
            .complete(&Clock(Timestamp::from_seconds(1006)));
    store.commit_withdrawal(&removed).unwrap();
    drop(store);

    let (mut store, gate) = three_rows::gate(&path).unwrap();
    let release = store.release_manual(&gate).unwrap();
    let queued = release.job();
    let split = store
        .split_cooldown(
            queued.id(),
            queued.revision(),
            Timestamp::from_seconds(1010),
        )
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
