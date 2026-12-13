// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit manual and onboarding release intents through the drawn UI.

use egui_kittest::{Harness, kittest::Queryable};
use tallyline_game::api::model::GameEnvironment;
use tallyline_reporting::api::model::{ReleaseBlockReason, Report, ReportId, ReportKey};
use tallyline_shared_kernel::api::model::{
    CommodityId, RowId, SubmissionMode, TerminalId, Timestamp, TradeSide, UexEnvironment,
};
use tallyline_submission::api::model::{AccountState, Persistence};
use tallyline_ui::api::model::{
    BackgroundEvent, BuildPresentation, GameWitnessView, SubmissionControl, SubmissionFeedback,
    SubmissionIntent, SubmissionUpdate,
};
use tallyline_ui::api::{Catalogue, ShellState, show_submission_controls};
use tallyline_workflows::api::model::{AppSettings, Theme};

#[path = "resources/fonts.rs"]
mod fonts;

fn account(name: &str) -> BackgroundEvent {
    BackgroundEvent::CredentialsUpdated {
        account: AccountState::Validated {
            username: name.to_owned(),
            validated_at: Timestamp::from_seconds(1000),
            persistence: Persistence::Session,
        },
        failure: None,
        available_token: true,
        fallback_available: false,
    }
}
#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_8_r_sub_9_r_ui_16__drawn_test_binds_displayed_account_and_passive_snapshots_do_not_complete_its_action()
 {
    let report = Report::manual(
        ReportId(1),
        ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live).unwrap(),
        Timestamp::from_seconds(900),
        Some("4.10.2"),
    )
    .unwrap();
    let mut shell = ShellState::default();
    shell.set_build_presentation(BuildPresentation::Release {
        version: "1.2.3".to_owned(),
        platform: "Windows".to_owned(),
        tag: "v1.2.3".to_owned(),
        commit: "a".repeat(40),
    });
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::System, true),
    ));
    shell.receive(account("dummy-a"));
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report.clone()],
        selected: Some(report.id()),
    });
    assert_eq!(shell.submission_mode(), SubmissionMode::Production);
    let catalogue = Catalogue::english().unwrap();
    let mut fonts = Some(fonts::font_files().unwrap());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(900.0, 1000.0))
        .build_ui_state(
            move |ui, shell: &mut ShellState| {
                if let Some(fonts) = fonts.take() {
                    tallyline_ui::api::configure_fonts(ui.ctx(), fonts);
                }
                show_submission_controls(ui, shell, &catalogue);
            },
            shell,
        );
    harness.run();
    harness.get_by_label("Send test through queue").click();
    harness.run();
    harness.state_mut().receive(account("dummy-b"));
    let SubmissionControl::Release {
        id,
        expected,
        account,
        intent,
    } = harness.state_mut().take_submission_command().unwrap()
    else {
        panic!("release intent expected")
    };
    assert_eq!((id, expected), (report.id(), report.version()));
    assert_eq!(account, "dummy-a");
    assert_eq!(intent, SubmissionIntent::OnboardingTest);
    assert!(harness.state().submission_busy());
    harness
        .state_mut()
        .receive(update(vec![report.clone()], None, false));
    assert!(harness.state().submission_busy());
    harness.state_mut().receive(update(
        vec![report.clone()],
        Some(SubmissionFeedback::Blocked(vec![
            ReleaseBlockReason::ObservationAgeUnconfirmed,
        ])),
        true,
    ));
    assert!(!harness.state().submission_busy());
    assert_eq!(harness.state().manual().selected(), Some(&report));
    assert!(!harness.state().dialogs().about_open());
    harness.run();
    harness
        .get_by_label("Confirm unchanged observation age")
        .click();
    harness.run();
    assert!(
        matches!(harness.state_mut().take_submission_command(),Some(SubmissionControl::ConfirmAge{id,expected}) if id==report.id() && expected==report.version())
    );
}

fn update(
    reports: Vec<Report>,
    feedback: Option<SubmissionFeedback>,
    completed: bool,
) -> BackgroundEvent {
    BackgroundEvent::SubmissionUpdated(Box::new(SubmissionUpdate {
        lifecycles: vec![],
        withdrawals: Default::default(),
        copy_sources: Default::default(),
        lifecycle_busy: false,
        lifecycle_account: None,
        assessed_at: Timestamp::from_seconds(0),
        client_version: None,
        service_fences: vec![],
        authenticated_quotas: vec![],
        jobs: vec![],
        mappings: vec![],
        waiting: vec![],
        reports,
        feedback,
        background_feedback: None,
        completed,
    }))
}

fn request_test(
    report: &Report,
    catalogue: Catalogue,
) -> std::io::Result<Harness<'static, ShellState>> {
    let mut shell = ShellState::default();
    shell.receive(BackgroundEvent::SettingsLoaded(AppSettings::default()));
    shell.receive(account("dummy-a"));
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report.clone()],
        selected: Some(report.id()),
    });
    let release = catalogue.text("release.test").to_owned();
    let mut fonts = Some(fonts::font_files()?);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 1200.0))
        .build_ui_state(
            move |ui, shell: &mut ShellState| {
                if let Some(fonts) = fonts.take() {
                    tallyline_ui::api::configure_fonts(ui.ctx(), fonts);
                }
                show_submission_controls(ui, shell, &catalogue);
            },
            shell,
        );
    harness.run();
    harness.get_by_label(&release).click();
    harness.run();
    assert!(matches!(
        harness.state_mut().take_submission_command(),
        Some(SubmissionControl::Release {
            intent: SubmissionIntent::OnboardingTest,
            ..
        })
    ));
    Ok(harness)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_17__blocked_rows_identify_the_commodity_and_reason_in_each_language() {
    let (mut report, first) = report_with_row(7, 42).unwrap();
    report.add_commodity(CommodityId(98)).unwrap();
    let third = report.add_commodity(CommodityId(56)).unwrap();
    report.set_stock(third, Some("5".parse().unwrap())).unwrap();
    for (catalogue, first_label, third_label) in [
        (
            Catalogue::english().unwrap(),
            "Row 1 · Commodity 42",
            "Row 3 · Commodity 56",
        ),
        (
            Catalogue::german().unwrap(),
            "Zeile 1 · Ware 42",
            "Zeile 3 · Ware 56",
        ),
    ] {
        let mut harness = request_test(&report, catalogue.clone()).unwrap();
        harness.state_mut().receive(update(
            vec![report.clone()],
            Some(SubmissionFeedback::Blocked(vec![
                ReleaseBlockReason::UnknownCommodity(third),
                ReleaseBlockReason::UnsupportedStock(first),
            ])),
            true,
        ));
        harness.run();
        harness.get_by_label(&format!(
            "{first_label} – {}",
            catalogue.text("release.stock")
        ));
        harness.get_by_label(&format!(
            "{third_label} – {}",
            catalogue.text("release.reference")
        ));
        assert!(harness.state_mut().take_submission_command().is_none());
    }
}

fn older_row(row: RowId) -> ReleaseBlockReason {
    ReleaseBlockReason::NewerObservationSent {
        row,
        observed_at: Timestamp::from_seconds(950),
    }
}

fn report_with_row(id: u64, commodity: u32) -> Option<(Report, RowId)> {
    let mut report = Report::manual(
        ReportId(id),
        ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live).ok()?,
        Timestamp::from_seconds(900),
        Some("4.10.2"),
    )
    .ok()?;
    let row = report.add_commodity(CommodityId(commodity)).ok()?;
    report.set_price(row, Some("123.45".parse().ok()?)).ok()?;
    report.set_stock(row, Some("0".parse().ok()?)).ok()?;
    report.set_status(row, std::num::NonZeroU8::new(3)).ok()?;
    Some((report, row))
}

#[test]
fn switching_accounts_hides_the_other_accounts_policy_and_history_but_keeps_age() {
    let (report, row) = report_with_row(7, 42).unwrap();
    let catalogue = Catalogue::english().unwrap();
    let policy = catalogue.text("queue.screenshot_required");
    let mut harness = request_test(&report, catalogue.clone()).unwrap();
    harness.state_mut().receive(update(
        vec![report],
        Some(SubmissionFeedback::Blocked(vec![
            ReleaseBlockReason::ImageRequired,
            older_row(row),
            ReleaseBlockReason::ObservationAgeUnconfirmed,
        ])),
        true,
    ));
    harness.run();
    harness.get_by_label(policy);
    harness.get_by_label("Send older row 1 anyway");
    harness.state_mut().receive(account("dummy-b"));
    harness.run();
    assert!(harness.query_by_label(policy).is_none());
    assert!(harness.query_by_label("Send older row 1 anyway").is_none());
    harness.get_by_label("Confirm unchanged observation age");
    assert!(harness.state_mut().take_submission_command().is_none());
}

#[test]
fn release_choices_belong_only_to_the_requested_report_and_version() {
    let (report, row) = report_with_row(7, 42).unwrap();
    let (other, second_row) = report_with_row(8, 56).unwrap();
    assert_eq!(row, second_row);
    assert_eq!(report.version(), other.version());
    let mut changed = report.clone();
    changed.set_price(row, Some("24".parse().unwrap())).unwrap();
    let mut harness = request_test(&report, Catalogue::english().unwrap()).unwrap();
    harness.state_mut().receive(update(
        vec![report.clone(), other.clone()],
        Some(SubmissionFeedback::Blocked(vec![
            older_row(row),
            ReleaseBlockReason::ObservationAgeUnconfirmed,
        ])),
        true,
    ));
    harness.run();
    let age = "Confirm unchanged observation age";
    let override_row = "Send older row 1 anyway";
    harness.get_by_label(age);
    harness.get_by_label(override_row);
    let mut switched = GameWitnessView::default();
    switched.settings.environment_mapping = switched
        .settings
        .environment_mapping
        .with_environment(GameEnvironment::Live, UexEnvironment::Ptu);
    harness
        .state_mut()
        .receive(BackgroundEvent::GameWitnessLoaded(switched));
    harness.run();
    assert!(harness.query_by_label(override_row).is_none());
    harness
        .state_mut()
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    harness.run();
    harness.get_by_label(override_row);
    for selected in [other, changed] {
        let id = selected.id();
        harness.state_mut().receive(BackgroundEvent::ReportsLoaded {
            reports: vec![selected],
            selected: Some(id),
        });
        harness.run();
        assert_eq!(harness.state().manual().selected().unwrap().id(), id);
        assert!(harness.query_by_label(override_row).is_none());
        assert!(harness.query_by_label(age).is_none());
        assert!(harness.state_mut().take_submission_command().is_none());
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_val_8_r_sub_8_r_ui_16__older_row_choice_shows_exact_values_and_keeps_the_failed_test_scope_after_global_mode_changes()
 {
    let (report, row) = report_with_row(2, 42).unwrap();
    let mut harness = request_test(&report, Catalogue::english().unwrap()).unwrap();
    harness.state_mut().receive(update(
        vec![report.clone()],
        Some(SubmissionFeedback::Blocked(vec![older_row(row)])),
        true,
    ));
    harness.state_mut().receive(BackgroundEvent::SettingsLoaded(
        AppSettings::default().with_submission_mode(Some(SubmissionMode::Production)),
    ));
    harness.run();
    harness.get_by_label("Row 1 · Commodity 42 · Price 123.45 · Stock 0 · Status 3");
    harness.get_by_label("Send older row 1 anyway").click();
    harness.run();
    let SubmissionControl::ConfirmNewer {
        id,
        expected,
        row: confirmed,
        evidence,
    } = harness.state_mut().take_submission_command().unwrap()
    else {
        panic!("explicit newer-row decision expected")
    };
    assert_eq!(
        (id, expected, confirmed),
        (report.id(), report.version(), row)
    );
    assert_eq!(evidence.account(), "dummy-a");
    assert_eq!(evidence.mode(), SubmissionMode::DryRun);
    assert_eq!(evidence.environment(), UexEnvironment::Live);
    assert_eq!(evidence.observed_at(), Timestamp::from_seconds(950));
    assert_eq!(harness.state().manual().selected(), Some(&report));
    assert!(!harness.state().dialogs().about_open());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_ui_16__committed_split_shows_two_released_reports_without_opening_a_dialog() {
    let mut shell = ShellState::default();
    shell.receive(update(vec![], Some(SubmissionFeedback::Split), true));
    let catalogue = Catalogue::english().unwrap();
    let mut fonts = Some(fonts::font_files().unwrap());
    let mut harness = Harness::builder().build_ui_state(
        move |ui, shell: &mut ShellState| {
            if let Some(fonts) = fonts.take() {
                tallyline_ui::api::configure_fonts(ui.ctx(), fonts);
            }
            show_submission_controls(ui, shell, &catalogue);
        },
        shell,
    );
    harness.run();
    harness.get_by_label("Split into two released Reports. Each repeats the normal send checks.");
    assert!(!harness.state().submission_busy());
    assert!(!harness.state().dialogs().about_open());
}
