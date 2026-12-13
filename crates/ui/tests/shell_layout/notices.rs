// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Concurrent global notices keep their explicit actions reachable.

use egui_kittest::kittest::Queryable;
use tallyline_shared_kernel::api::model::{
    CommodityId, ReportId, RowId, SubmissionMode, TerminalId, Timestamp, TradeSide, UexEnvironment,
};
use tallyline_submission::api::model::{
    AccountState, InvalidSubmission, JobId, NotProcessed, PayloadHash, Persistence,
    ReceiptDecision, SubmissionCorrection, SubmissionHeader, SubmissionJob, SubmissionPauseReason,
    SubmissionRejection, SubmissionRequest, SubmissionResolutionAction, SubmissionResult,
    SubmissionRow, SubmissionServiceCause, SubmissionServiceFence, SubmissionWait,
    SubmissionWaitReason, UexErrorCode,
};
use tallyline_ui::api::model::{
    BackgroundEvent, BackgroundFailure, InvalidSetting, SettingsCommand, SubmissionUpdate, View,
};
use tallyline_workflows::api::model::{
    AppSettings, ReleaseVersion, Theme, UiLanguage, UpdateChecks, UpdateStatus,
};

#[test]
fn persistent_worker_notices_follow_the_saved_language_without_showing_schema_keys() {
    let mut harness = super::shell(egui::vec2(1100.0, 800.0)).unwrap();
    let english = super::Catalogue::english().unwrap();
    let german = super::Catalogue::german().unwrap();
    harness.state_mut().shell.receive(BackgroundEvent::Failure(
        BackgroundFailure::StoragePermissions,
    ));
    harness.run();
    let key = "feedback-storage_permissions";
    assert!(harness.query_by_label(english.text(key)).is_some());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::default().with_ui_language(UiLanguage::German),
        ));
    harness.run();
    assert!(harness.query_by_label(english.text(key)).is_none());
    assert!(harness.query_by_label(german.text(key)).is_some());
    let setting = "settings.stock_percent";
    let issue = InvalidSetting::new(setting, Some("31"));
    let message = german.invalid_setting(&issue);
    harness.state_mut().shell.receive(BackgroundEvent::Failure(
        BackgroundFailure::InvalidSettings(vec![issue]),
    ));
    harness.run();
    assert!(message.contains("31\u{a0}%"));
    assert!(message.contains("20\u{a0}%"));
    assert!(!message.contains(setting));
    assert!(harness.query_by_label(&message).is_some());
    assert_eq!(harness.state().shell.view(), View::Reference);
    assert!(harness.state().commands.is_empty());
}

fn queued(id: u64) -> Result<SubmissionJob, InvalidSubmission> {
    SubmissionJob::queued(
        JobId(id),
        SubmissionRequest::new(
            SubmissionHeader {
                report: ReportId(id),
                report_version: 1,
                account: "fixture-original".to_owned(),
                mode: SubmissionMode::DryRun,
                terminal: TerminalId(11),
                side: TradeSide::Buy,
                environment: UexEnvironment::Live,
                game_version: "4.10.2".to_owned(),
                faction_affinity: None,
                observed_at: Timestamp::from_seconds(100),
            },
            vec![SubmissionRow::new(
                RowId(1),
                CommodityId(42),
                "1".parse().map_err(|_| InvalidSubmission)?,
                "0".parse().map_err(|_| InvalidSubmission)?,
                1,
            )?],
        )?,
    )
}

#[test]
fn an_uncertain_earlier_attempt_replaces_the_automatic_timer_with_review() {
    use tallyline_submission::api::model::SubmissionHoldReason;

    let mut harness = super::shell(egui::vec2(800.0, 640.0)).unwrap();
    let held = completed(2, SubmissionResult::Held(SubmissionHoldReason::Cooldown)).unwrap();
    let timer = "Next cooldown ends 1970-01-01 00:06:55 UTC";
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SubmissionUpdated(Box::new(update(vec![
            held,
        ]))));
    harness.run();
    harness.get_by_label(timer);
    let unknown = completed(1, SubmissionResult::Unknown).unwrap();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SubmissionUpdated(Box::new(update(vec![
            unknown,
        ]))));
    harness.run();
    assert!(harness.query_by_label(timer).is_none());
    harness.get_by_label("Review queue: 2");
    assert_eq!(harness.state().shell.view(), View::Reference);
    assert!(
        harness
            .state_mut()
            .shell
            .take_submission_command()
            .is_none()
    );
}

fn sending(id: u64) -> Result<SubmissionJob, String> {
    queued(id)
        .map_err(|error| format!("{error:?}"))?
        .begin(Timestamp::from_seconds(110), PayloadHash::new([1; 32]))
        .map_err(|error| format!("{error:?}"))
}

fn completed(id: u64, result: SubmissionResult) -> Result<SubmissionJob, String> {
    sending(id)?
        .complete(result, Timestamp::from_seconds(115))
        .map_err(|error| format!("{error:?}"))
}

fn rejected(id: u64, correction: SubmissionCorrection) -> Result<SubmissionJob, String> {
    let code = UexErrorCode::new("opaque_refusal".to_owned()).ok_or("invalid refusal fixture")?;
    let result = SubmissionResult::Rejected(SubmissionRejection::new(code, correction));
    completed(id, result)
}

fn update(jobs: Vec<SubmissionJob>) -> SubmissionUpdate {
    SubmissionUpdate {
        lifecycles: vec![],
        withdrawals: Default::default(),
        copy_sources: Default::default(),
        lifecycle_busy: false,
        lifecycle_account: None,
        assessed_at: Timestamp::from_seconds(120),
        client_version: None,
        service_fences: vec![],
        authenticated_quotas: vec![],
        jobs,
        mappings: vec![],
        waiting: vec![],
        reports: vec![],
        feedback: None,
        background_feedback: None,
        completed: false,
    }
}

#[test]
fn unavailable_copy_shows_its_own_reason_until_the_private_crop_recovers() {
    use tallyline_ui::api::model::{ResolutionQueueAction, SubmissionControl, SubmissionFeedback};
    let job = rejected(88, SubmissionCorrection::ReviewClient).unwrap();
    let snapshot = || {
        let mut current = update(vec![job.clone()]);
        current.copy_sources.insert(job.id(), job.revision());
        BackgroundEvent::SubmissionUpdated(Box::new(current))
    };
    let mut harness = super::shell(egui::vec2(1200.0, 1000.0)).unwrap();
    let shell = &mut harness.state_mut().shell;
    shell.receive(snapshot());
    shell.show_submission_queue();
    harness.run();
    let label = "Duplicate as new Draft 88";
    harness.get_by_label(label).focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(harness.state().shell.submission_busy());
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SubmissionUpdated(Box::new(update(vec![
        job.clone(),
    ]))));
    shell.receive(snapshot());
    assert!(shell.take_submission_command().is_none());
    assert!(!shell.submission_busy());
    harness.run();
    harness.get_by_label(label).focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(matches!(
        harness.state_mut().shell.take_submission_command(),
        Some(SubmissionControl::Resolve {
            id,
            expected,
            action: ResolutionQueueAction::DuplicateAsDraft,
        }) if id == job.id() && expected == job.revision()
    ));
    let mut failure = update(vec![job.clone()]);
    failure.completed = true;
    failure.feedback = Some(SubmissionFeedback::AttachmentUnavailable);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SubmissionUpdated(Box::new(failure)));
    harness.run();
    let catalogue = super::Catalogue::english().unwrap();
    let reason = catalogue.text("queue-copy_evidence");
    harness.get_by_label(reason);
    assert!(
        harness
            .query_by_label(catalogue.text("queue-unavailable"))
            .is_none()
    );
    assert!(!harness.state().shell.submission_busy());
    assert!(harness.query_by_label(label).is_none());
    harness.state_mut().shell.receive(snapshot());
    harness.run();
    harness.get_by_label(label);
    for text in [
        reason,
        catalogue.text("release-working_copy"),
        catalogue.text("queue-unavailable"),
    ] {
        assert!(harness.query_by_label(text).is_none());
    }
}

#[test]
fn concurrent_account_update_and_storage_notices_keep_actions_visible_at_double_scale() {
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, 2.0).unwrap();
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::SettingsLoaded(
                AppSettings::from_persisted(theme, false)
                    .with_update_state(UpdateChecks::Enabled, None),
            ));
        let job = completed(
            1,
            SubmissionResult::NotProcessed(NotProcessed::ConnectFailure),
        )
        .unwrap();
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::SubmissionUpdated(Box::new(update(vec![
                job,
            ]))));
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::CredentialsUpdated {
                account: AccountState::Validated {
                    username: "fixture-current".to_owned(),
                    validated_at: Timestamp::from_seconds(120),
                    persistence: Persistence::Session,
                },
                failure: None,
                available_token: true,
                fallback_available: false,
            });
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::UpdateChecked(UpdateStatus::Available(
                ReleaseVersion::parse("v2.0.1").unwrap(),
            )));
        harness.state_mut().shell.receive(BackgroundEvent::Failure(
            BackgroundFailure::StorageUnavailable,
        ));
        harness.run();
        assert!(harness.query_by_label("Held: 1").is_some());
        assert!(harness.query_by_label("Review queue: 1").is_none());
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 320.0));
        for label in [
            "Review queued submissions",
            "Keep pending for their released accounts",
            "Dismiss update notice",
        ] {
            harness
                .get_by_role_and_label(egui::Role::Button, label)
                .focus();
            harness.run();
            let action = harness.get_by_role_and_label(egui::Role::Button, label);
            assert!(action.is_focused());
            assert!(
                viewport.contains_rect(action.rect()),
                "{theme:?} {label}: {:?}",
                action.rect()
            );
            assert!(
                action.rect().bottom() <= harness.get_by_label("Saved submissions: 1").rect().top(),
                "Notice action stays above status"
            );
            let search = harness.query_by_label("Search terminals");
            if let Some(search) = search {
                assert!(
                    action.rect().bottom() <= search.rect().top(),
                    "Notice focus must stay in its own visible region: {label} {:?} {:?}",
                    action.rect(),
                    search.rect()
                );
            }
            harness.key_press(egui::Key::Space);
            harness.run();
        }
        assert_eq!(harness.state().shell.view(), View::Queue);
        assert!(
            harness
                .query_by_label("Review queued submissions")
                .is_none()
        );
        assert!(
            harness
                .state()
                .commands
                .contains(&SettingsCommand::DismissUpdate)
        );
        assert_eq!(
            harness.state().shell.notice(),
            Some(&BackgroundFailure::StorageUnavailable)
        );
        assert_eq!(harness.state().shell.submission_jobs().len(), 1);
        assert!(!harness.state().shell.dialogs().about_open());
    }
}

#[test]
fn queue_summary_distinguishes_decisions_from_history_and_automatic_waits() {
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, 2.0).unwrap();
        harness.run();
        harness.get_by_label("Search terminals").focus();
        harness.run();
        let resolved = completed(6, SubmissionResult::Unknown)
            .unwrap()
            .resolve_delivery(SubmissionResolutionAction::Decision {
                decision: ReceiptDecision::Received,
                at: Timestamp::from_seconds(118),
            })
            .unwrap();
        let mut publication = update(vec![
            completed(1, SubmissionResult::Unknown).unwrap(),
            completed(2, SubmissionResult::Paused(SubmissionPauseReason::AppToken)).unwrap(),
            completed(3, SubmissionResult::DryRunSucceeded).unwrap(),
            queued(4).unwrap(),
            queued(5).unwrap(),
            resolved,
            completed(
                7,
                SubmissionResult::Paused(SubmissionPauseReason::UpdateRequired),
            )
            .unwrap(),
        ]);
        publication.service_fences.push(
            SubmissionServiceFence::new(SubmissionServiceCause::AccountPause, JobId(2), 3).unwrap(),
        );
        publication.waiting = vec![
            SubmissionWait {
                job: JobId(4),
                revision: 1,
                reason: SubmissionWaitReason::CooldownUntil(Timestamp::from_seconds(300)),
                next_check: None,
            },
            SubmissionWait {
                job: JobId(5),
                revision: 1,
                reason: SubmissionWaitReason::AccountChanged,
                next_check: None,
            },
        ];
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::SubmissionUpdated(Box::new(publication)));
        harness.run();
        assert!(harness.get_by_label("Search terminals").is_focused());
        assert_eq!(harness.state().shell.view(), View::Reference);
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 320.0));
        for label in [
            "Review queue: 4",
            "Account check needed",
            "Next cooldown ends 1970-01-01 00:05:00 UTC",
        ] {
            let rect = harness.get_by_label(label).rect();
            assert!(viewport.contains_rect(rect), "{theme:?} {label} {rect:?}");
        }
        assert!(
            harness
                .query_by_role_and_label(egui::Role::Button, "Account check needed")
                .is_none()
        );
        harness.get_by_label("Review queue: 4").focus();
        harness.key_press(egui::Key::Space);
        harness.run();
        assert_eq!(harness.state().shell.view(), View::Queue);
        assert!(
            harness
                .state_mut()
                .shell
                .take_submission_command()
                .is_none()
        );
    }
}

#[test]
fn token_quota_remains_visible_without_a_job_or_unsolicited_navigation() {
    let mut harness = super::shell(egui::vec2(800.0, 640.0)).unwrap();
    let mut publication = update(Vec::new());
    publication.service_fences.push(
        SubmissionServiceFence::new(SubmissionServiceCause::DailyQuota, JobId(1), 3).unwrap(),
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SubmissionUpdated(Box::new(publication)));
    harness.run();
    assert_eq!(harness.state().shell.view(), View::Reference);
    harness.get_by_label("Token quota reached").click();
    harness.run();
    assert_eq!(harness.state().shell.view(), View::Queue);
    harness.get_by_label("Requests using this app token are held: its daily quota is exhausted.");
}

#[test]
fn quota_at_the_attempt_limit_needs_review_even_without_retry_permission() {
    let mut harness = super::shell(egui::vec2(800.0, 640.0)).unwrap();
    let mut job = completed(
        1,
        SubmissionResult::NotProcessed(NotProcessed::ConnectFailure),
    )
    .unwrap();
    for (at, reason) in [
        (120, NotProcessed::ConnectFailure),
        (135, NotProcessed::DailyQuota),
    ] {
        job = job
            .retry()
            .unwrap()
            .begin(Timestamp::from_seconds(at), PayloadHash::new([1; 32]))
            .unwrap()
            .complete(
                SubmissionResult::NotProcessed(reason),
                Timestamp::from_seconds(at),
            )
            .unwrap();
    }
    let cancelled = job.cancel().unwrap();
    let mut publication = update(vec![job]);
    publication.assessed_at = Timestamp::from_seconds(140);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SubmissionUpdated(Box::new(publication)));
    harness.run();
    harness.get_by_label("Review queue: 1").click();
    harness.run();
    harness.get_by_label(
        "Automatic attempts are exhausted. Cancel this report to review and release it again.",
    );
    assert!(harness.query_by_label("Retry now 1").is_none());
    let mut publication = update(vec![cancelled, queued(1).unwrap()]);
    publication.assessed_at = Timestamp::from_seconds(145);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SubmissionUpdated(Box::new(publication)));
    harness.run();
    assert!(harness.query_by_label("Review queue: 1").is_none());
    assert!(harness.query_by_label("Cancel submission 1").is_none());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_17_q_automated_r_ui_17a_q_tree__unknown_delivery_is_a_stable_passive_notice() {
    use egui::accesskit::Live;
    use egui_kittest::kittest::NodeT;

    let mut harness = super::shell(egui::vec2(1000.0, 800.0)).unwrap();
    let sending_earlier_revision = sending(44).unwrap();
    let sending = sending(42).unwrap();
    let unknown = completed(42, SubmissionResult::Unknown).unwrap();
    let second = completed(43, SubmissionResult::Unknown).unwrap();
    let historic = completed(44, SubmissionResult::Unknown).unwrap();
    let snapshot = |jobs| BackgroundEvent::SubmissionUpdated(Box::new(update(jobs)));
    let message = "The outcome of submission 42 is unknown. Check the receipt in the queue.";
    let other = "The outcome of submission 43 is unknown. Check the receipt in the queue.";
    let history = "The outcome of submission 44 is unknown. Check the receipt in the queue.";
    harness.state_mut().shell.receive(snapshot(vec![
        sending.clone(),
        queued(43).unwrap(),
        sending_earlier_revision,
        historic,
    ]));
    harness.run();
    harness.get_by_label("Search terminals").focus();
    harness.run();
    assert!(harness.query_by_label(message).is_none());
    assert!(harness.query_by_label(history).is_none());
    harness
        .state_mut()
        .shell
        .receive(snapshot(vec![unknown.clone()]));
    harness.run();
    let notice = harness.get_by_label(message);
    let initial = notice.accesskit_node().id();
    assert_eq!(notice.accesskit_node().live(), Live::Polite);
    assert!(harness.get_by_label("Search terminals").is_focused());
    harness
        .state_mut()
        .shell
        .receive(snapshot(vec![unknown.clone(), sending, second]));
    harness.run();
    assert_eq!(harness.get_by_label(message).accesskit_node().id(), initial);
    let other_id = harness.get_by_label(other).accesskit_node().id();
    assert_ne!(other_id, initial);
    let resolved = unknown
        .resolve_delivery(SubmissionResolutionAction::Decision {
            decision: ReceiptDecision::Received,
            at: Timestamp::from_seconds(118),
        })
        .unwrap();
    harness.state_mut().shell.receive(snapshot(vec![resolved]));
    harness.run();
    assert!(harness.query_by_label(message).is_none());
    assert_eq!(harness.get_by_label(other).accesskit_node().id(), other_id);
    assert!(harness.get_by_label("Search terminals").is_focused());
    assert_eq!(harness.state().shell.view(), View::Reference);
    assert!(
        harness
            .state_mut()
            .shell
            .take_submission_command()
            .is_none()
    );
    assert!(harness.state().commands.is_empty());
}

#[test]
fn the_first_result_after_an_empty_snapshot_can_already_need_review() {
    let mut harness = super::shell(egui::vec2(1000.0, 800.0)).unwrap();
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SubmissionUpdated(Box::new(update(vec![]))));
    shell.receive(BackgroundEvent::SubmissionUpdated(Box::new(update(vec![
        completed(42, SubmissionResult::Unknown).unwrap(),
    ]))));
    harness.run();
    harness
        .get_by_label("The outcome of submission 42 is unknown. Check the receipt in the queue.");
    assert!(
        harness
            .state_mut()
            .shell
            .take_submission_command()
            .is_none()
    );
}

#[path = "rejections.rs"]
mod rejections;
