// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quota persistence when a removal response arrives immediately before shutdown.

use super::super::quota;
use super::scenario::Scenario;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_app::api::{CpuWorker, SubmissionControlError, SubmissionQueueController};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::SubmissionQuotaRepository;
use tallyline_submission::api::model::{
    ReleaseToken, SubmissionRepositoryError, TokenQuotaObservation, TokenQuotaReset, TokenScope,
    WithdrawalFailure, WithdrawalOutcome,
};
use tallyline_workflows::api::SubmissionWithdrawalStore;

pub(super) fn observation(scope: Option<TokenScope>) -> TokenQuotaObservation {
    TokenQuotaObservation::new(
        scope,
        Some(TokenQuotaReset::new(
            Timestamp::from_seconds(1300),
            Some(Timestamp::from_seconds(1004)),
        )),
    )
}

fn begin(
    name: &str,
) -> (
    Scenario,
    SubmissionQueueController,
    TokenScope,
    ReleaseToken,
) {
    let mut scenario = Scenario::start(name, Some(WithdrawalFailure::DailyQuota), None);
    let token = "dummy-packaged-a";
    quota::select_packaged(&mut scenario.application, token).expect("bind token");
    let scope = scenario
        .application
        .token_scope(Some(token))
        .expect("token scope");
    let mut controller = scenario.open(None);
    let release = ReleaseToken::new(token.to_owned()).expect("release token");
    controller
        .withdraw_selected(
            scenario.job.id(),
            scenario.job.revision(),
            scenario.selection,
            &scenario.application,
            Some(&release),
        )
        .expect("admit removal");
    (scenario, controller, scope, release)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11_r_api_3__shutdown_saves_the_quota_before_the_removal_refusal() {
    CpuWorker::start("withdrawal-quota", || {
        let (scenario, mut controller, scope, _release) = begin("withdrawal-quota");
        super::until(|| {
            controller.shutdown().expect("save pending quota");
            !controller.withdrawal_busy()
        });
        drop(controller);
        let mut store = SqliteReferenceCache::open(&scenario.path).expect("reopen");
        let ledger = store
            .load_withdrawal(scenario.job.id())
            .expect("ledger")
            .expect("removal");
        assert_eq!(
            ledger.outcome(scenario.selection.row),
            Some(&WithdrawalOutcome::Failed(WithdrawalFailure::DailyQuota))
        );
        assert_eq!(
            store.authenticated_quotas().expect("saved token hold"),
            [observation(Some(scope))]
        );
        drop(store);
        scenario.finish(0);
    })
    .expect("start quota test")
    .finish()
    .expect("finish quota test");
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_11_r_nf_11__failed_quota_save_keeps_the_removal_pending_until_shutdown_retry() {
    CpuWorker::start("withdrawal-quota-fault", || {
        let (scenario, mut controller, scope, release) = begin("withdrawal-quota-fault");
        let fault = rusqlite::Connection::open(&scenario.path).expect("fault database");
        fault
            .execute_batch(
                "CREATE TRIGGER refuse_quota BEFORE INSERT ON authenticated_token_quotas
             BEGIN SELECT RAISE(ABORT, 'injected quota failure'); END;",
            )
            .expect("refuse quota writes");
        let unavailable =
            SubmissionControlError::Repository(SubmissionRepositoryError::Unavailable);
        super::until(|| {
            controller.tick(&scenario.application, Some(&release)) == Err(unavailable.clone())
        });
        assert_eq!(controller.shutdown(), Err(unavailable));
        assert!(controller.withdrawal_busy());
        let mut observer = SqliteReferenceCache::open(&scenario.path).expect("observer");
        let pending = observer
            .load_withdrawal(scenario.job.id())
            .expect("ledger")
            .expect("intent");
        assert!(pending.pending(scenario.selection.row).is_some());
        assert!(
            observer
                .authenticated_quotas()
                .expect("failed save")
                .is_empty()
        );
        fault
            .execute_batch("DROP TRIGGER refuse_quota")
            .expect("allow quota writes");
        drop(fault);
        controller.shutdown().expect("save held answer");
        assert!(!controller.withdrawal_busy());
        drop(controller);
        let saved = observer
            .load_withdrawal(scenario.job.id())
            .expect("updated ledger")
            .expect("removal");
        assert_eq!(
            saved.outcome(scenario.selection.row),
            Some(&WithdrawalOutcome::Failed(WithdrawalFailure::DailyQuota))
        );
        assert_eq!(
            observer.authenticated_quotas().expect("durable hold"),
            [observation(Some(scope))]
        );
        drop(observer);
        scenario.finish(0);
    })
    .expect("start quota failure test")
    .finish()
    .expect("finish quota failure test");
}
