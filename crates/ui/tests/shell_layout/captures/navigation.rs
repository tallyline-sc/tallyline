// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Navigation between images awaiting a channel decision.

use egui::accesskit::{Live, Role};
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::{EnvironmentChoice, FolderEvidence};
use tallyline_game::api::model::GameEnvironment;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

const GERMAN: &str = include_str!("../../../languages/de-DE/queue.ftl");
const JUMP: &str = "Next image awaiting a channel";
const TWO_PENDING: &str = "2 images awaiting channel confirmation";

#[test]
fn restored_images_can_be_opened_without_waiting_for_new_reference_data() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800., 640.), Theme::HighContrast, 2.)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::HighContrast, true)
            .with_ui_language(UiLanguage::English),
    ));
    shell.leave_settings();
    shell.receive(BackgroundEvent::OcrDraftsLoaded(Ok(Vec::new())));
    harness.run();
    let action = "Check reference data";
    harness.get_by_role_and_label(Role::Button, action).focus();
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(super::admission(1, FolderEvidence::default()));
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, action);
    crate::control_paint::assert_focused_visible(&harness, &button, action)?;
    harness
        .get_by_role_and_label(Role::Button, "Review 1 imported image")
        .focus();
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(super::admission(2, FolderEvidence::default()));
    harness.run();
    let action = "Review 2 imported images";
    let button = harness.get_by_role_and_label(Role::Button, action);
    crate::control_paint::assert_focused_visible(&harness, &button, action)?;
    harness.key_press(Key::Enter);
    harness.run();
    harness.get_by_label("Waiting for the first successful game version refresh.");
    let menu = "Queue and history";
    let target = harness.get_by_role_and_label(Role::Button, menu);
    assert!(target.is_focused());
    assert!(crate::input_frame_paint::visible(&harness, target.rect()));
    harness.state_mut().shell.receive(super::versions(20));
    harness.run();
    harness.get_by_label(TWO_PENDING);
    harness.get_by_label("Image 1 of 2");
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
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_17_q_automated_r_ui_17a_q_tree__pending_navigation_wraps_without_assigning_a_channel()
-> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 2.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    for id in 1..=64 {
        let channel = match id {
            4 | 60 => None,
            _ => Some(GameEnvironment::Live),
        };
        shell.receive(super::admission(
            id,
            FolderEvidence {
                from_path: channel,
                ..FolderEvidence::default()
            },
        ));
    }
    shell.receive(super::admission(4, FolderEvidence::default()));
    harness.run();
    assert!(harness.query_by_label(JUMP).is_none());
    assert!(harness.query_by_label(TWO_PENDING).is_none());
    harness.state_mut().shell.receive(super::versions(20));
    harness.run();
    assert_eq!(
        harness.get_by_label(TWO_PENDING).accesskit_node().live(),
        Live::Polite
    );
    harness.get_by_label("Channel detected from the folder path");
    harness.get_by_role_and_label(Role::Button, JUMP).focus();
    harness.run();
    for number in [4, 60, 4] {
        let jump = harness.get_by_role_and_label(Role::Button, JUMP);
        assert!(jump.is_focused());
        assert!(jump.rect().top() >= 0.0 && jump.rect().bottom() <= 320.0);
        harness.key_press(Key::Space);
        harness.run();
        harness.get_by_role_and_label(Role::Group, &format!("Image {number}"));
        harness.get_by_role_and_label(
            Role::Button,
            &format!("Use LIVE for image {number} · UEX LIVE"),
        );
    }
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_assignment()
            .is_none()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_only_pending_destination_keeps_focus_on_navigation_and_announces_the_image()
-> Result<(), String> {
    let (mut harness, ticket) = super::pending_choice(FolderEvidence::default())?;
    harness.get_by_label(TWO_PENDING);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureAssignment {
            ticket,
            outcome: Ok(()),
        });
    harness.run();
    harness.get_by_label("1 image awaiting channel confirmation");
    harness.get_by_role_and_label(Role::Button, JUMP).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert!(harness.query_by_label(JUMP).is_none());
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Previous image")
            .is_focused()
    );
    assert_eq!(
        harness.get_by_label("Image 2 of 2").accesskit_node().live(),
        Live::Polite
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
fn the_jump_survives_translation_and_a_delayed_confirmation_preserves_the_visible_image()
-> Result<(), String> {
    let (mut harness, ticket) = super::pending_choice(FolderEvidence::default())?;
    harness.get_by_role_and_label(Role::Button, JUMP).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::default().with_ui_language(UiLanguage::German),
    ));
    harness.run();
    let german = Catalogue::german().map_err(|error| error.to_string())?;
    let jump =
        harness.get_by_role_and_label(Role::Button, german.text("queue.capture_next_pending"));
    let count = crate::translation::german(
        GERMAN,
        "queue-capture_pending",
        &[("number", "2"), ("count", "2")],
    )
    .ok_or("missing translated count")?;
    let summary = harness.get_by_label(&count);
    assert!(jump.is_focused());
    assert!(
        jump.accesskit_node()
            .data()
            .described_by()
            .contains(&summary.accesskit_node().locate().0)
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureAssignment {
            ticket,
            outcome: Ok(()),
        });
    harness.run();
    let previous =
        harness.get_by_role_and_label(Role::Button, german.text("queue.capture_previous"));
    assert!(previous.is_focused());
    assert!(harness.query_by_label(&count).is_none());
    let singular = crate::translation::german(
        GERMAN,
        "queue-capture_pending",
        &[("number", "1"), ("count", "one")],
    )
    .ok_or("missing German singular")?;
    harness.get_by_label(&singular);
    assert!(
        harness
            .query_by_label(german.text("queue.capture_next_pending"))
            .is_none()
    );
    harness.key_press(Key::Space);
    harness.run();
    let source = german.text("queue.capture_source_user");
    assert_ne!(source, german.text("app.name"));
    harness.get_by_label(source);
    Ok(())
}

#[test]
fn tab_order_links_both_navigation_actions_and_the_fixed_channel_is_visible() -> Result<(), String>
{
    let (mut harness, _) = super::pending_choice(FolderEvidence {
        choice: EnvironmentChoice::Fixed(GameEnvironment::Ptu),
        ..FolderEvidence::default()
    })?;
    harness
        .get_by_role_and_label(Role::Button, "Next image")
        .click();
    harness.run();
    harness.get_by_label("Channel set for the folder");
    harness
        .state_mut()
        .shell
        .receive(super::admission(3, FolderEvidence::default()));
    harness.run();
    let next = "Next image";
    harness.get_by_role_and_label(Role::Button, next).focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, JUMP)
            .is_focused()
    );
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, next)
            .is_focused()
    );
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_l10n_1__pending_quantities_and_image_totals_follow_the_language() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Light, 1.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    shell.receive(super::versions(20));
    for id in 1..=1_234 {
        shell.receive(super::admission(id, FolderEvidence::default()));
    }
    harness.run();
    harness.get_by_label("1,234 images awaiting channel confirmation");
    harness.get_by_label("Image 1 of 1,234");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::default().with_ui_language(UiLanguage::German),
        ));
    harness.run();
    for (id, args) in [
        (
            "queue-capture_pending",
            &[("number", "1.234"), ("count", "1234")][..],
        ),
        (
            "queue-capture_position",
            &[("number", "1"), ("total", "1.234")][..],
        ),
    ] {
        let translated =
            crate::translation::german(GERMAN, id, args).ok_or("missing German quantity")?;
        harness.get_by_label(&translated);
    }
    Ok(())
}

#[test]
fn the_last_unconfirmed_image_keeps_its_warning_and_a_saved_choice_clears_the_count()
-> Result<(), String> {
    for outcome in [
        Ok(()),
        Err(tallyline_ui::api::model::CaptureChoiceError::Unconfirmed),
    ] {
        let (mut harness, ticket) = super::pending_choice(FolderEvidence {
            from_path: Some(GameEnvironment::Ptu),
            ..FolderEvidence::default()
        })?;
        let count = "1 image awaiting channel confirmation";
        harness.get_by_label(count);
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::CaptureAssignment { ticket, outcome });
        harness.run();
        assert_eq!(harness.query_by_label(count).is_some(), outcome.is_err());
        assert_eq!(
            harness.query_by_label(super::UNCONFIRMED).is_some(),
            outcome.is_err()
        );
        assert!(harness.query_by_label(JUMP).is_none());
        assert!(harness.query_by_label(super::FIRST_LIVE).is_none());
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::SettingsLoaded(
                AppSettings::default().with_ui_language(UiLanguage::German),
            ));
        harness.run();
        let zero = crate::translation::german(
            GERMAN,
            "queue-capture_pending",
            &[("number", "0"), ("count", "other")],
        )
        .ok_or("missing German count")?;
        assert!(harness.query_by_label(&zero).is_none());
    }
    Ok(())
}
