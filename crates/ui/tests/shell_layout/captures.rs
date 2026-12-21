// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive admission and accessible channel choices through the desktop shell.

#[path = "captures/history.rs"]
mod history;
#[path = "captures/ocr.rs"]
mod ocr;
#[path = "captures/recovery.rs"]
mod recovery;
pub(super) use recovery::texture;
#[path = "captures/shop.rs"]
mod shop;
#[path = "captures/time.rs"]
mod time;

#[path = "captures/navigation.rs"]
mod navigation;

use crate::Fixture;
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::{
    CaptureOrigin, CaptureTime, CaptureTimeSettings, EnvironmentSource, FileArrival,
    FolderEvidence, FrozenAssignment, ImportedCapture, LocalResolution, PendingReason,
};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_reference_data::api::model::{Endpoint, GameVersions, ReferenceDataRefreshed};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp, UexEnvironment};
use tallyline_ui::api::model::{
    BackgroundEvent, BackgroundFailure, GameWitnessView, ImportIssue, ImportState, ImportSummary,
    LocalCommand, View,
};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

fn capture_id(number: u16) -> CaptureId {
    let mut digest = [0; 32];
    digest.as_chunks_mut::<2>().0.fill(number.to_be_bytes());
    CaptureId::from_sha256(digest)
}

fn admission(id: u16, evidence: FolderEvidence) -> BackgroundEvent {
    at_time(
        id,
        evidence,
        CaptureTime::from_resolution(
            None,
            Timestamp::from_seconds(10),
            FileArrival::Imported,
            CaptureTimeSettings::default(),
        ),
    )
}

fn at_time(id: u16, evidence: FolderEvidence, time: CaptureTime) -> BackgroundEvent {
    let image = CaptureOrigin {
        id: capture_id(id),
        time,
    };
    BackgroundEvent::CaptureImported(ImportedCapture::from_folder(
        image,
        evidence,
        &EnvironmentMapping::default(),
    ))
}

fn versions(seconds: u64) -> BackgroundEvent {
    published(seconds, "4.9")
}

fn published(seconds: u64, live: &str) -> BackgroundEvent {
    BackgroundEvent::GameVersionsObserved(ReferenceDataRefreshed {
        endpoint: Endpoint::GameVersions,
        fetched_at: Timestamp::from_seconds(seconds),
        game_versions: Some(GameVersions {
            live: live.to_owned(),
            ptu: None,
        }),
    })
}

#[test]
fn the_first_pair_reveals_a_conflict_without_stealing_focus_or_choosing_for_the_user()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    harness.run();
    harness.get_by_label("Search terminals").focus();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(admission(
        1,
        FolderEvidence {
            from_path: Some(GameEnvironment::Live),
            observed_at_capture: Some(GameEnvironment::Ptu),
            ..FolderEvidence::default()
        },
    ));
    harness.run();
    assert_eq!(harness.state().shell.view(), View::Reference);
    assert!(harness.get_by_label("Search terminals").is_focused());
    harness.state_mut().shell.show_submission_queue();
    harness.run();
    harness.get_by_role_and_label(Role::Group, "Image 1");
    harness.get_by_label("1970-01-01 00:00:10 UTC");
    harness.get_by_label("Time from file modification");
    harness.get_by_label("Check the capture time before releasing the report.");
    harness.get_by_label("Waiting for the first successful game version refresh.");
    assert!(
        harness
            .query_by_label_contains("Use PTU for image")
            .is_none()
    );
    harness.state_mut().shell.receive(versions(20));
    harness.run();
    harness.get_by_label("The folder indicates LIVE. The game was running on PTU. Choose the channel for this image.");
    for (channel, target) in [
        ("LIVE", "LIVE"),
        ("HOTFIX", "LIVE"),
        ("PTU", "PTU"),
        ("EPTU", "PTU"),
        ("TECH-PREVIEW", "PTU"),
    ] {
        harness.get_by_role_and_label(
            Role::Button,
            &format!("Use {channel} for image 1 · UEX {target}"),
        );
    }
    let choice = "Use EPTU for image 1 · UEX PTU";
    harness.get_by_role_and_label(Role::Button, choice).focus();
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(admission(2, FolderEvidence::default()));
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, choice);
    assert!(button.is_focused());
    assert!(button.rect().bottom() <= 320.0);
    harness.key_press(Key::Space);
    harness.run();
    let saving = harness.get_by_label("Saving the game channel for image 1.");
    assert_eq!(saving.accesskit_node().live(), Live::Polite);
    assert!(
        harness
            .query_by_label_contains("Ready for recognition")
            .is_none()
    );
    assert!(harness.query_by_label(choice).is_none());
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::AssignCapture {
        ticket,
        expected,
        chosen,
    }) = shell.take_capture_assignment()
    else {
        return Err("missing user choice".to_owned());
    };
    assert_eq!(expected.origin().id, capture_id(1));
    assert_eq!(expected.origin(), chosen.origin());
    assert_eq!(
        expected.assignment(),
        FrozenAssignment::Pending(PendingReason::Conflict {
            folder: GameEnvironment::Live,
            observed: GameEnvironment::Ptu,
        })
    );
    assert_eq!(
        chosen.assignment(),
        FrozenAssignment::Bound {
            channel: GameEnvironment::Eptu,
            environment: UexEnvironment::Ptu,
            source: EnvironmentSource::User,
        }
    );
    assert!(shell.take_capture_assignment().is_none());
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket: ticket.wrapping_add(1),
        outcome: Ok(()),
    });
    harness.run();
    harness.get_by_label("Saving the game channel for image 1.");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureAssignment {
            ticket,
            outcome: Ok(()),
        });
    harness.run();
    let ready = harness.get_by_label("Ready for recognition · EPTU · UEX PTU");
    assert_eq!(ready.accesskit_node().live(), Live::Polite);
    harness.get_by_label("Game version unknown. Release blocked.");
    assert!(harness.query_by_label(choice).is_none());
    let next = harness.get_by_role_and_label(Role::Button, "Next image");
    assert!(next.is_focused());
    harness.key_press(Key::Space);
    harness.run();
    harness.get_by_label("The folder has no known game channel. Choose one for this image.");
    harness.get_by_role_and_label(Role::Button, "Use LIVE for image 2 · UEX LIVE");
    let previous = harness.get_by_role_and_label(Role::Button, "Previous image");
    assert!(previous.is_focused());
    assert!(previous.rect().bottom() <= 320.0, "{:?}", previous.rect());
    previous.click();
    harness.run();
    harness.get_by_label("Ready for recognition · EPTU · UEX PTU");
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn refresh_conflicts_are_visible_and_recovery_preserves_accessible_decisions() -> Result<(), String>
{
    let mut harness = crate::configured_shell(egui::vec2(1100.0, 800.0), Theme::Light, 1.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    shell.receive(versions(20));
    shell.receive(admission(
        3,
        FolderEvidence {
            from_path: Some(GameEnvironment::Hotfix),
            ..FolderEvidence::default()
        },
    ));
    shell.receive(BackgroundEvent::GameVersionsRejected);
    harness.run();
    let issue = "The game version history could not be updated. Check the system clock and refresh reference data.";
    harness.get_by_label(issue);
    harness.get_by_label("Ready for recognition · HOTFIX · UEX LIVE");
    harness.get_by_label("Check the game version · 4.9");
    let shell = &mut harness.state_mut().shell;
    shell.receive(versions(30));
    shell.receive(admission(4, FolderEvidence::default()));
    harness.run();
    assert!(harness.query_by_label(issue).is_none());
    harness
        .get_by_role_and_label(Role::Button, "Next image")
        .click();
    harness.run();
    harness.get_by_label("Waiting for game channel settings.");
    assert!(
        harness
            .query_by_label_contains("Use PTU for image")
            .is_none()
    );
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::default().with_ui_language(UiLanguage::German),
    ));
    harness.run();
    let catalogue = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    harness.get_by_label(catalogue.text("queue.capture_unknown"));
    harness.get_by_label(catalogue.text("queue.capture_modified"));
    harness.get_by_label(catalogue.text("queue.capture_check_time"));
    harness.get_by_role_and_label(Role::Button, catalogue.text("queue.capture_previous"));
    Ok(())
}

#[test]
fn a_history_warning_never_reverses_keyboard_navigation_and_choices_show_the_real_mapping()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(1100.0, 800.0), Theme::Dark, 1.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    let mut witness = GameWitnessView::default();
    witness.settings.environment_mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Eptu, UexEnvironment::Live);
    shell.receive(BackgroundEvent::GameWitnessLoaded(witness));
    shell.receive(versions(20));
    for id in 1..=3 {
        shell.receive(admission(id, FolderEvidence::default()));
    }
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Next image")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Next image")
        .focus();
    harness.run();
    harness.state_mut().shell.receive(versions(10));
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Next image")
            .is_focused()
    );
    harness.key_press(Key::Space);
    harness.run();
    harness.get_by_role_and_label(Role::Group, "Image 3");
    harness.state_mut().shell.receive(versions(30));
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Previous image")
            .is_focused()
    );
    harness
        .get_by_role_and_label(Role::Button, "Use EPTU for image 3 · UEX LIVE")
        .click();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::AssignCapture { ticket, .. }) = shell.take_capture_assignment() else {
        return Err("missing request for image 3".to_owned());
    };
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    harness
        .get_by_role_and_label(Role::Button, "Previous image")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Group, "Image 2");
    assert!(
        harness
            .query_by_label_contains("Use EPTU for image")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Next image")
        .focus();
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureAssignment {
            ticket,
            outcome: Ok(()),
        });
    harness.run();
    let next = harness.get_by_role_and_label(Role::Button, "Next image");
    assert!(next.is_focused());
    harness.get_by_role_and_label(Role::Button, "Use EPTU for image 2 · UEX PTU");
    next.click();
    harness.run();
    harness.get_by_label("Ready for recognition · EPTU · UEX LIVE");
    Ok(())
}

const FIRST_LIVE: &str = "Use LIVE for image 1 · UEX LIVE";
const UNCONFIRMED: &str =
    "Could not confirm the saved channel for image 1. Restart Tallyline to check it.";

fn pending_choice(second: FolderEvidence) -> Result<(Harness<'static, Fixture>, u64), String> {
    let mut harness = crate::configured_shell(egui::vec2(1100.0, 800.0), Theme::Dark, 1.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(versions(20));
    shell.receive(admission(1, FolderEvidence::default()));
    shell.receive(admission(2, second));
    harness.run();
    harness
        .query_by_role_and_label(Role::Button, FIRST_LIVE)
        .ok_or("missing LIVE choice for image 1")?
        .click();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::AssignCapture { ticket, .. }) = shell.take_capture_assignment() else {
        return Err("missing request for image 1".to_owned());
    };
    Ok((harness, ticket))
}

#[test]
fn only_a_stopped_settings_worker_ends_an_outstanding_choice_without_a_reply() -> Result<(), String>
{
    let (mut harness, ticket) = pending_choice(FolderEvidence::default())?;
    harness.state_mut().shell.receive(BackgroundEvent::Failure(
        BackgroundFailure::StorageUnavailable,
    ));
    harness.run();
    let saving = "Saving the game channel for image 1.";
    harness.get_by_label(saving);
    let shell = &mut harness.state_mut().shell;
    assert!(shell.ready());
    shell.receive(BackgroundEvent::SettingsStopped(
        BackgroundFailure::StorageUnavailable,
    ));
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket,
        outcome: Ok(()),
    });
    harness.run();
    assert!(!harness.state().shell.ready());
    assert_eq!(
        harness.state().shell.notice(),
        Some(&BackgroundFailure::StorageUnavailable)
    );
    assert!(harness.query_by_label(saving).is_none());
    assert!(
        harness
            .query_by_label_contains("Ready for recognition")
            .is_none()
    );
    let warning = harness.get_by_label(UNCONFIRMED);
    assert_eq!(warning.accesskit_node().live(), Live::Polite);
    harness
        .get_by_role_and_label(Role::Button, "Next image")
        .click();
    harness.run();
    harness.get_by_label("Restart Tallyline before choosing another game channel.");
    assert!(
        harness
            .query_by_label_contains("Use LIVE for image")
            .is_none()
    );
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_assignment()
            .is_none()
    );
    Ok(())
}

#[test]
fn a_failed_channel_write_is_announced_after_moving_to_a_ready_image() -> Result<(), String> {
    let (mut harness, ticket) = pending_choice(FolderEvidence {
        from_path: Some(GameEnvironment::Hotfix),
        ..FolderEvidence::default()
    })?;
    harness
        .get_by_role_and_label(Role::Button, "Next image")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Group, "Image 2");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureAssignment {
            ticket,
            outcome: Err(tallyline_ui::api::model::CaptureChoiceError::Unconfirmed),
        });
    harness.run();
    let warning = harness.get_by_label(UNCONFIRMED);
    assert_eq!(warning.accesskit_node().live(), Live::Polite);
    harness.get_by_label("Ready for recognition · HOTFIX · UEX LIVE");
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Previous image")
            .is_focused()
    );
    Ok(())
}

#[test]
fn an_undelivered_choice_can_be_retried_but_an_unconfirmed_write_cannot() -> Result<(), String> {
    let (mut harness, first) = pending_choice(FolderEvidence::default())?;
    harness
        .state_mut()
        .shell
        .capture_assignment_undelivered(first);
    harness.run();
    let failed =
        harness.get_by_label("Could not send the choice for image 1. Choose a channel again.");
    assert_eq!(failed.accesskit_node().live(), Live::Polite);
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_assignment()
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, FIRST_LIVE)
        .click();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let Some(LocalCommand::AssignCapture { ticket, .. }) = shell.take_capture_assignment() else {
        return Err("missing retry".to_owned());
    };
    assert!(ticket > first);
    shell.capture_assignment_undelivered(first);
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket: first,
        outcome: Ok(()),
    });
    harness.run();
    harness.get_by_label("Saving the game channel for image 1.");
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket,
        outcome: Err(tallyline_ui::api::model::CaptureChoiceError::Unconfirmed),
    });
    shell.receive(BackgroundEvent::CaptureAssignment {
        ticket,
        outcome: Ok(()),
    });
    harness.run();
    assert_eq!(
        harness.get_by_label(UNCONFIRMED).accesskit_node().live(),
        Live::Polite
    );
    assert!(harness.query_by_label(FIRST_LIVE).is_none());
    assert!(
        harness
            .query_by_label_contains("Ready for recognition")
            .is_none()
    );
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_assignment()
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Next image")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Use LIVE for image 2 · UEX LIVE");
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::default().with_ui_language(UiLanguage::German),
    ));
    harness.run();
    let catalogue = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    harness
        .get_by_role_and_label(Role::Button, catalogue.text("queue.capture_previous"))
        .click();
    harness.run();
    let translated = crate::translation::german(
        include_str!("../../languages/de-DE/queue.ftl"),
        "queue-capture_choice_uncertain",
        &[("number", "1")],
    )
    .ok_or("missing German channel warning")?;
    harness.get_by_label(&translated);
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_assignment()
            .is_none()
    );
    Ok(())
}

#[test]
fn the_capture_card_distinguishes_a_patch_gap_from_an_uncertain_clock() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, 2.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    let live = FolderEvidence {
        from_path: Some(GameEnvironment::Live),
        ..FolderEvidence::default()
    };
    let instant = Timestamp::from_seconds(10);
    let time = CaptureTime::from_resolution(
        Some(LocalResolution::Unique(instant)),
        instant,
        FileArrival::Imported,
        CaptureTimeSettings::default(),
    );
    shell.receive(at_time(1, live, time));
    shell.receive(versions(5));
    harness.run();
    harness.get_by_label("Time from the file name");
    assert!(
        harness
            .query_by_label_contains("Check the capture time")
            .is_none()
    );
    let provisional = harness.get_by_label("Provisional game version · 4.9");
    assert_eq!(provisional.accesskit_node().live(), Live::Polite);
    harness.state_mut().shell.receive(published(15, "4.10"));
    harness.run();
    harness.get_by_label("Check which game version was active · 4.9 or 4.10");
    assert!(harness.query_by_label_contains("Provisional").is_none());
    assert!(
        harness
            .query_by_label_contains("Check the capture time")
            .is_none()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_clock_warning_follows_each_image_when_the_time_source_changes() -> Result<(), String> {
    struct At(Timestamp);

    impl tallyline_shared_kernel::api::Clock for At {
        fn now(&self) -> Timestamp {
            self.0
        }
    }

    let mut harness = crate::configured_shell(egui::vec2(1024.0, 768.0), Theme::Light, 1.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    let live = FolderEvidence {
        from_path: Some(GameEnvironment::Live),
        ..FolderEvidence::default()
    };
    let instant = Timestamp::from_seconds(10);
    let at = At(instant);
    let paste = CaptureTime::paste(&at);
    let watched = CaptureTime::from_resolution(
        None,
        instant,
        FileArrival::Watched {
            first_seen: instant,
        },
        CaptureTimeSettings::default(),
    );
    let overlap = CaptureTime::from_resolution(
        Some(LocalResolution::Overlap {
            first: instant,
            second: Timestamp::from_seconds(3610),
        }),
        instant,
        FileArrival::Imported,
        CaptureTimeSettings::default(),
    );
    shell.receive(versions(5));
    shell.receive(versions(15));
    shell.receive(at_time(1, live, paste));
    shell.receive(at_time(2, live, paste.confirm(instant).ok_or("time")?));
    shell.receive(at_time(3, live, CaptureTime::clipboard_event(&at)));
    shell.receive(at_time(4, live, watched));
    shell.receive(at_time(5, live, overlap));
    harness.run();
    harness.get_by_label("Time of pasting or dropping the image");
    harness.get_by_label("Check the capture time before releasing the report.");
    for label in [
        "Time confirmed by you",
        "Time of the clipboard change",
        "Time from file modification",
    ] {
        harness
            .get_by_role_and_label(Role::Button, "Next image")
            .click();
        harness.run();
        harness.get_by_label(label);
        harness.get_by_label("Game version confirmed · 4.9");
        assert!(
            harness
                .query_by_label_contains("Check the capture time")
                .is_none()
        );
    }
    harness
        .get_by_role_and_label(Role::Button, "Next image")
        .click();
    harness.run();
    harness.get_by_label("Time from the file name");
    harness.get_by_label("Check the capture time before releasing the report.");
    harness.get_by_label("Check the game version · 4.9");
    Ok(())
}

fn german_scan(
    outcome: &str,
    [imported, skipped, older, affected]: [&str; 4],
) -> Result<String, String> {
    let source = include_str!("../../languages/de-DE/queue.ftl");
    let status = crate::translation::german(source, outcome, &[])
        .ok_or_else(|| format!("missing translated outcome {outcome}"))?;
    crate::translation::german(
        source,
        "queue-capture_scan_summary",
        &[
            ("outcome", &status),
            ("imported", imported),
            ("skipped", skipped),
            ("older", older),
            ("affected", affected),
        ],
    )
    .ok_or_else(|| "missing translated scan summary".to_owned())
}

#[test]
fn the_latest_scan_keeps_partial_counts_and_reports_reasons_without_opening_a_dialog()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    harness.run();
    harness.get_by_label("Search terminals").focus();
    harness.run();
    let stopped = ImportSummary {
        state: ImportState::RegisterError,
        imported: 2,
        skipped: 3,
        older: 4,
        issues: [(ImportIssue::FileSize, 1), (ImportIssue::Decode, 2)].into(),
    };
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderScanned(stopped));
    harness.run();
    assert!(harness.get_by_label("Search terminals").is_focused());
    harness.state_mut().shell.show_submission_queue();
    harness.run();
    let result = harness.get_by_label(
        "Import blocked. Tallyline could not confirm which images were saved. Check the image list. \
         Imported 2 · Skipped 3 · Outside the time filter 4 · Affected entries 3",
    );
    assert_eq!(result.accesskit_node().live(), Live::Polite);
    harness.get_by_label("File too large · 1");
    harness.get_by_label("Cannot read the image. Check whether it opens in an image viewer. · 2");
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::default().with_ui_language(UiLanguage::German),
    ));
    harness.run();
    harness.get_by_label(&german_scan(
        "queue-capture_scan_register_error",
        ["2", "3", "4", "3"],
    )?);
    let catalogue = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    let too_large = catalogue.text("queue.capture_scan_file_size");
    let detail = crate::translation::german(
        include_str!("../../languages/de-DE/queue.ftl"),
        "queue-capture_count",
        &[("reason", too_large), ("count", "1")],
    )
    .ok_or("missing translated entry count")?;
    harness.get_by_label(&detail);
    let cancelled = ImportSummary {
        state: ImportState::Cancelled,
        imported: 0,
        skipped: 1,
        older: 0,
        issues: Default::default(),
    };
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::FolderScanned(cancelled));
    harness.run();
    let cancelled = german_scan("queue-capture_scan_cancelled", ["0", "1", "0", "0"])?;
    let live_id = harness.get_by_label(&cancelled).accesskit_node().id();
    assert!(harness.query_by_label_contains(too_large).is_none());
    let scans = [(5, 2, ["5", "1", "2", "3"]), (6, 3, ["6", "1", "2", "4"])];
    for (imported, failures, expected) in scans {
        let completed = ImportSummary {
            state: ImportState::Complete,
            imported,
            skipped: 1,
            older: 2,
            issues: [(ImportIssue::FileSize, 1), (ImportIssue::Decode, failures)].into(),
        };
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::FolderScanned(completed));
        harness.run();
        let label = german_scan("queue-capture_scan_with_issues", expected)?;
        let summary = harness.get_by_label(&label);
        assert_eq!(summary.accesskit_node().live(), Live::Polite);
        assert_eq!(summary.accesskit_node().id(), live_id);
    }
    assert!(harness.state().commands.is_empty());
    Ok(())
}
