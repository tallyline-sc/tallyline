// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Durable checks before authorising a remote row removal.

use super::withdrawal_origin;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{
    LifecycleRefresh, RowEditability, SubmissionRepositoryError, UexLifecycleObservation,
    UexReportStatus, WithdrawalSelection,
};
use tallyline_workflows::api::{SubmissionLifecycleStore, SubmissionWithdrawalStore};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_10__consolidation_prevents_a_claim_even_with_an_editable_flag() {
    let directory = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
    let withdrawal_origin::Origin {
        mut store,
        job,
        receipts,
        ..
    } = withdrawal_origin::accepted(&directory.path().join("consolidated.db"));
    let read = store
        .claim_lifecycle_read(
            &job,
            LifecycleRefresh::Manual,
            Timestamp::from_seconds(1062),
        )
        .unwrap()
        .unwrap();
    let observation = UexLifecycleObservation::new(
        receipts[0].clone(),
        UexReportStatus::Consolidated,
        RowEditability::Editable,
        Timestamp::from_seconds(1063),
    );
    let current = store.commit_lifecycle_read(&read, &[observation]).unwrap();
    let selection = WithdrawalSelection {
        row: receipts[0].row(),
        lifecycle_revision: current.revision(),
        withdrawal_revision: None,
    };
    assert!(matches!(
        store.claim_withdrawal(&job, selection, Timestamp::from_seconds(1064)),
        Err(SubmissionRepositoryError::Invalid)
    ));
    assert!(store.load_withdrawal(job.id()).unwrap().is_none());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11__a_durable_service_hold_blocks_removal_before_intent() {
    use tallyline_submission::api::SubmissionJobRepository;
    use tallyline_submission::api::model::{
        NotProcessed, PayloadHash, SubmissionCommand, SubmissionHoldReason, SubmissionPauseReason,
        SubmissionResult,
    };
    use tallyline_workflows::api::ManualReleaseStore;

    for result in [
        SubmissionResult::Held(SubmissionHoldReason::ApiChanged),
        SubmissionResult::Paused(SubmissionPauseReason::AppToken),
        SubmissionResult::NotProcessed(NotProcessed::DailyQuota),
    ] {
        let directory = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
        let path = directory.path().join("hold.db");
        let origin = withdrawal_origin::accepted(&path);
        drop(origin.store);
        let (mut store, gate) = super::support::stored_gate(&path).unwrap();
        let release = store.release_manual(&gate).unwrap();
        let sending = release
            .job()
            .apply(SubmissionCommand::Begin {
                at: Timestamp::from_seconds(1300),
                payload_hash: PayloadHash::new([9; 32]),
                date_added: Timestamp::from_seconds(900),
            })
            .unwrap();
        store.save(&sending).unwrap();
        let refusal = sending
            .state()
            .apply(SubmissionCommand::Complete {
                at: Timestamp::from_seconds(1301),
                result,
            })
            .unwrap();
        store.save(&refusal).unwrap();
        let selection = WithdrawalSelection {
            row: origin.receipts[0].row(),
            lifecycle_revision: origin.lifecycle.revision(),
            withdrawal_revision: None,
        };
        assert!(matches!(
            store.claim_withdrawal(&origin.job, selection, Timestamp::from_seconds(1302)),
            Err(SubmissionRepositoryError::Conflict)
        ));
        assert!(store.load_withdrawal(origin.job.id()).unwrap().is_none());
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4__new_reads_after_reopening_skip_only_confirmed_removals() {
    use tallyline_adapter_storage::api::SqliteReferenceCache;

    let directory = tempfile::tempdir_in(std::env::temp_dir()).unwrap();
    let path = directory.path().join("remaining.db");
    let mut origin = withdrawal_origin::accepted(&path);
    remove_first(&mut origin);
    drop(origin.store);
    let mut reopened = SqliteReferenceCache::open(&path).unwrap();
    let first = origin.receipts[0].row();
    for (refresh, seconds) in [
        (LifecycleRefresh::Manual, 1062),
        (LifecycleRefresh::Automatic, 1362),
    ] {
        let read = reopened
            .claim_lifecycle_read(&origin.job, refresh, Timestamp::from_seconds(seconds))
            .unwrap()
            .unwrap();
        assert!(read.targets().eq(&origin.receipts[1..]));
        assert_eq!(read.lifecycle().receipts(), origin.receipts);
        assert_eq!(
            read.lifecycle().row_admitted_at(first),
            origin.lifecycle.row_admitted_at(first)
        );
        assert_eq!(
            read.lifecycle().observation(first),
            origin.lifecycle.observation(first)
        );
    }
}

fn remove_first(origin: &mut withdrawal_origin::Origin) -> u64 {
    use tallyline_submission::api::model::WithdrawalResponse;

    let first = &origin.receipts[0];
    let claim = origin
        .store
        .claim_withdrawal(
            &origin.job,
            WithdrawalSelection {
                row: first.row(),
                lifecycle_revision: origin.lifecycle.revision(),
                withdrawal_revision: None,
            },
            Timestamp::from_seconds(1004),
        )
        .unwrap();
    let completion =
        WithdrawalResponse::try_removed(claim, first.id(), Timestamp::from_seconds(1005))
            .unwrap()
            .complete(&super::Clock(Timestamp::from_seconds(1006)));
    origin
        .store
        .commit_withdrawal(&completion)
        .unwrap()
        .revision()
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_nf_11__inconsistent_removals_refuse_new_claims_and_retained_history() {
    use tallyline_adapter_storage::api::SqliteReferenceCache;
    use tallyline_reporting::api::{ReportHistoryRepository, RepositoryError};

    for tamper in [
        "UPDATE reports SET payload=json_remove(payload,'$.lifecycle.withdrawn_rows')",
        "UPDATE reports SET payload=json_set(payload,'$.lifecycle.release.mode','dry_run')",
        "UPDATE reports SET payload=json_set(payload,'$.lifecycle.release.account','another')",
        "UPDATE reports SET payload=json_set(payload,'$.game_version','other')",
        "UPDATE reports SET payload=json_set(payload,'$.rows[0].price','123.47')",
        "UPDATE reports SET phase='withdrawn', payload=json_set(payload,'$.lifecycle.state','withdrawn')",
        "UPDATE reports SET payload=json_insert(payload,'$.lifecycle.withdrawn_rows[#]',?1)",
        "UPDATE reports SET payload=json_set(payload,'$.lifecycle.withdrawn_rows[0]',?1)",
        "DELETE FROM submission_withdrawals",
    ] {
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let path = directory.path().join("mismatch.db");
        let mut origin = withdrawal_origin::accepted(&path);
        let revision = remove_first(&mut origin);
        drop(origin.store);
        let second = origin.receipts[1].row();
        let database = rusqlite::Connection::open(&path).unwrap();
        let mut statement = database.prepare(tamper).unwrap();
        let params = [i64::try_from(second.0).unwrap()];
        let values =
            rusqlite::params_from_iter(params.into_iter().take(statement.parameter_count()));
        assert_eq!(statement.execute(values).unwrap(), 1);
        drop(statement);
        drop(database);
        let mut reopened = SqliteReferenceCache::open(&path).unwrap();
        let selection = WithdrawalSelection {
            row: second,
            lifecycle_revision: origin.lifecycle.revision(),
            withdrawal_revision: Some(revision),
        };
        assert!(
            matches!(
                reopened.claim_withdrawal(&origin.job, selection, Timestamp::from_seconds(1007)),
                Err(SubmissionRepositoryError::Invalid)
            ),
            "{tamper}"
        );
        assert!(
            matches!(
                reopened.retained_report(origin.report.id()),
                Err(RepositoryError::Invalid)
            ),
            "{tamper}"
        );
    }
}

#[test]
fn refreshed_deviation_preserves_withdrawal_of_unchanged_values() {
    use tallyline_adapter_storage::api::SqliteReferenceCache;
    use tallyline_reporting::api::ReportHistoryRepository;
    use tallyline_reporting::api::model::Deviation;

    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = directory.path().join("deviation.db");
    let mut origin = withdrawal_origin::accepted(&path);
    let id = origin.report.id();
    let row = &origin.report.rows()[0];
    assert_ne!(row.price_deviation(), Some(Deviation::NoReference));
    drop(origin.store);
    let database = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(
        database.execute(
            "UPDATE reports SET version=version+1, payload=json_set(payload,'$.rows[0].price_decision.deviation','no-reference')",
            [],
        ).unwrap(),
        1,
    );
    drop(database);
    origin.store = SqliteReferenceCache::open(&path).unwrap();
    let refreshed = origin.store.retained_report(id).unwrap().unwrap();
    assert_eq!(
        refreshed.rows()[0].price_deviation(),
        Some(Deviation::NoReference)
    );
    assert_eq!(refreshed.rows()[0].price(), row.price());
    super::withdraw(&mut origin, 0, Timestamp::from_seconds(1007));
    let after = origin.store.retained_report(id).unwrap().unwrap();
    assert_eq!(after.rows(), refreshed.rows());
    assert_eq!(after.withdrawn_rows(), &[refreshed.rows()[0].id()]);
}
