// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Startup refusals before any saved preferences are available.

use egui::accesskit::{Live, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::{BackgroundEvent, BackgroundFailure, View};
use tallyline_ui::api::{Catalogue, ShellState};
use tallyline_workflows::api::model::{AppSettings, Theme};

#[test]
fn a_blocked_start_announces_the_reason_in_the_system_language_and_stays_blocked()
-> Result<(), String> {
    let size = egui::vec2(800., 640.);
    let zoom = 2.;
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size / zoom);
    for (catalogue, resources, first, second) in [
        (
            Catalogue::english(),
            include_str!("../../languages/en-GB/feedback.ftl"),
            "1970-01-01 00:00:01.234 UTC",
            "1970-01-02 00:00:01.234 UTC",
        ),
        (
            Catalogue::german(),
            include_str!("../../languages/de-DE/feedback.ftl"),
            "01.01.1970 00:00:01,234 UTC",
            "02.01.1970 00:00:01,234 UTC",
        ),
    ] {
        let catalogue = catalogue.map_err(|error| error.to_string())?;
        let expected = |key: &str| {
            resources
                .lines()
                .find_map(|line| line.split_once(" = ").filter(|(id, _)| *id == key))
                .map(|(_, text)| text)
                .ok_or_else(|| format!("missing {key}"))
        };
        let messages = [
            expected("feedback-restore_required")?.replace("{ $time }", first),
            expected("feedback-newer_database")?.to_owned(),
            expected("feedback-newer_database_with_backup")?.replace("{ $time }", second),
            expected("feedback-invalid_backup")?.to_owned(),
            expected("feedback-rollback_required")?.to_owned(),
        ];
        let failures = [
            BackgroundFailure::RestoreRequired {
                taken_at: Timestamp::from_millis(1234),
            },
            BackgroundFailure::NewerDatabase,
            BackgroundFailure::NewerDatabaseWithBackup {
                taken_at: Timestamp::from_millis(86_401_234),
            },
            BackgroundFailure::InvalidBackup,
            BackgroundFailure::RollbackRequired,
        ];
        for (failure, message) in failures.into_iter().zip(&messages) {
            let mut harness = crate::shell_with_state(
                size,
                Theme::HighContrast,
                zoom,
                ShellState::default(),
                catalogue.clone(),
            )?;
            harness
                .state_mut()
                .shell
                .receive(BackgroundEvent::SettingsStopped(failure));
            harness.run();
            let notice = harness.get_by_role_and_label(Role::Label, message);
            assert_eq!(notice.accesskit_node().live(), Live::Polite);
            assert!(
                viewport.contains_rect(notice.rect()),
                "{message} {:?}",
                notice.rect()
            );
            assert!(harness.query_by_role(Role::Dialog).is_none());
            assert!(harness.query_by_role(Role::Button).is_none());
            assert!(!harness.state().shell.ready());
            harness
                .state_mut()
                .shell
                .receive(BackgroundEvent::SettingsLoaded(AppSettings::default()));
            harness.run();
            harness.get_by_role_and_label(Role::Label, message);
            assert_eq!(harness.state().shell.view(), View::Onboarding);
            assert!(!harness.state().shell.ready());
            assert!(harness.state().commands.is_empty());
        }
    }
    Ok(())
}
