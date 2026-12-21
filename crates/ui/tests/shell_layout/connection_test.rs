// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit UEX connectivity checks alongside the local support preview.

use crate::Fixture;
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_reference_data::api::model::{ApiStatus, ConnectionBody, ConnectionResult};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, LocalCommand};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_15_r_ui_17a_q_tree__testing_the_connection_preserves_the_local_preview_and_focus() {
    let mut harness = crate::shell(egui::vec2(800.0, 640.0)).unwrap();
    let catalogue = Catalogue::english().unwrap();
    super::open_preview(&mut harness, &catalogue, AppSettings::default()).unwrap();

    assert!(harness.state_mut().shell.take_connection_test().is_none());
    let label = "Test UEX connection";
    let action = harness.get_by_role_and_label(Role::Button, label);
    assert!(!action.accesskit_node().is_disabled());
    action.focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, label)
        .click_accesskit();
    harness.run();
    let action = harness.get_by_role_and_label(Role::Button, label);
    assert!(action.is_focused());
    assert!(action.accesskit_node().is_busy());
    assert!(action.accesskit_node().is_disabled());
    let pending = harness.get_by_role_and_label(Role::Label, "Testing the UEX connection…");
    assert_eq!(pending.accesskit_node().live(), Live::Polite);
    take_request(&mut harness);
    harness.key_press(Key::Space);
    harness.run();
    assert!(harness.state_mut().shell.take_connection_test().is_none());

    let directory = catalogue.text("menu.export_directory");
    harness
        .get_by_role_and_label(Role::TextInput, directory)
        .focus();
    harness.run();
    respond(
        &mut harness,
        ConnectionResult::Responded {
            http_status: 200,
            body: ConnectionBody::StatusLevels { buy: 4, sell: 3 },
        },
    );
    let message = harness.get_by_role_and_label(
        Role::Label,
        "HTTP 200 · API ok. UEX returned status levels for buying (4) and selling (3).",
    );
    assert_eq!(message.accesskit_node().live(), Live::Polite);
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, directory)
            .is_focused()
    );
    for file in ["build.txt", "settings.txt"] {
        harness.get_by_role_and_label(Role::Document, file);
    }
    let shell = &mut harness.state_mut().shell;
    assert!(shell.credentials_mut().take_command().is_none());
    assert!(shell.take_diagnostic_export().is_none());
    assert!(harness.state().commands.is_empty());
}

fn take_request(harness: &mut Harness<'_, Fixture>) {
    let shell = &mut harness.state_mut().shell;
    assert!(matches!(
        shell.take_connection_test(),
        Some(LocalCommand::TestConnection)
    ));
    assert!(shell.take_connection_test().is_none());
}

fn respond(harness: &mut Harness<'_, Fixture>, result: ConnectionResult) {
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ConnectionTested {
            result,
            observed_at: Timestamp::from_seconds(120),
        });
    harness.run();
    assert!(harness.state_mut().shell.take_connection_test().is_none());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_15_r_ui_17a_q_tree__the_keyboard_test_discloses_the_request_and_reveals_the_reply() {
    let catalogue = Catalogue::german().unwrap();
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Dark, 2.0).unwrap();
    let settings =
        AppSettings::from_persisted(Theme::Dark, true).with_ui_language(UiLanguage::German);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(settings));
    super::open_diagnostics(&mut harness, &catalogue);
    assert!(harness.state_mut().shell.take_connection_test().is_none());

    let label = catalogue.text("menu.connection_test");
    let action = harness.get_by_role_and_label(Role::Button, label);
    let descriptions = action.accesskit_node().data().described_by();
    for text in [
        "GET https://api.uexcorp.uk/2.0/commodities_status/",
        catalogue.text("menu.connection_disclosure"),
        catalogue.text("menu.connection_policy"),
    ] {
        let field = harness.get_by_role_and_label(Role::Label, text);
        assert!(
            descriptions.contains(&field.accesskit_node().locate().0),
            "{text}"
        );
    }
    action.focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    take_request(&mut harness);
    let ray = "abcd1234-FRA";
    respond(
        &mut harness,
        ConnectionResult::Responded {
            http_status: 403,
            body: ConnectionBody::NonJson {
                cf_ray: Some(ray.to_owned()),
            },
        },
    );
    let text = crate::translation::german(
        include_str!("../../languages/de-DE/menu.ftl"),
        "menu-connection_non_json",
        &[
            ("http", "403"),
            ("time", "01.01.1970 00:02:00 UTC"),
            ("ray", ray),
        ],
    )
    .expect("German connection diagnostic");
    let message = harness.get_by_role_and_label(Role::Label, &text);
    assert_eq!(message.accesskit_node().live(), Live::Polite);
    assert!(
        harness.ctx.content_rect().contains_rect(message.rect()),
        "{:?}",
        message.rect()
    );
    crate::control_paint::assert_focused_visible(
        &harness,
        &harness.get_by_role_and_label(Role::Button, label),
        label,
    )
    .unwrap();
    assert!(
        harness
            .state_mut()
            .shell
            .credentials_mut()
            .take_command()
            .is_none()
    );
}

#[test]
fn only_a_new_activation_replaces_a_completed_connection_test() {
    let catalogue = Catalogue::english().unwrap();
    let mut harness = crate::shell(egui::vec2(800.0, 640.0)).unwrap();
    super::open_diagnostics(&mut harness, &catalogue);
    let label = catalogue.text("menu.connection_test");
    harness.get_by_role_and_label(Role::Button, label).focus();
    harness.run();
    for (result, expected) in [
        (
            ConnectionResult::TimedOut,
            catalogue.text("menu.connection_timeout"),
        ),
        (
            ConnectionResult::Responded {
                http_status: 503,
                body: ConnectionBody::Rejected(ApiStatus::Masked),
            },
            "HTTP 503 · API withheld. UEX refused the request. Try again later.",
        ),
    ] {
        harness.key_press(Key::Space);
        harness.run();
        take_request(&mut harness);
        respond(&mut harness, result);
        respond(&mut harness, ConnectionResult::Unavailable);
        let message = harness.get_by_role_and_label(Role::Label, expected);
        assert_eq!(message.accesskit_node().live(), Live::Polite);
        assert!(
            harness
                .get_by_role_and_label(Role::Button, label)
                .is_focused()
        );
    }
}
