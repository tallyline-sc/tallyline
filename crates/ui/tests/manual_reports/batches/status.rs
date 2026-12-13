// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Localised recovery when only the other side has status codes.

#[path = "../../resources/translation.rs"]
mod translation;

use super::support;
use egui::accesskit::{Invalid, Live, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_reference_data::api::ReferenceApplication;
use tallyline_reference_data::api::model::UexEnvironment;
use tallyline_reporting::api::{ManualEdit, RepositoryError};
use tallyline_shared_kernel::api::model::{Timestamp, TradeSide};
use tallyline_ui::api::model::{BackgroundEvent, ManualCommand};
use tallyline_ui::api::{Catalogue, ShellState};

#[test]
fn the_current_side_determines_whether_a_listed_status_can_be_chosen()
-> Result<(), Box<dyn std::error::Error>> {
    let german = |id| {
        translation::german(
            include_str!("../../../languages/de-DE/manual.ftl"),
            id,
            &[("commodity", "42")],
        )
        .ok_or("Missing German status error")
    };
    for (catalogue, unavailable, unknown) in [
        (
            Catalogue::english()?,
            "No status codes are available for commodity 42 on this side. Refresh reference data or clear the field.".to_owned(),
            "Invalid status for commodity 42. Enter a listed code or clear the field.".to_owned(),
        ),
        (
            Catalogue::german()?,
            german("manual-status_unavailable")?,
            german("manual-invalid_status")?,
        ),
    ] {
        let field = format!("{} 42", catalogue.text("manual.status_for"));
        let sell = catalogue.text("manual.sell").to_owned();
        let mut harness = support::localised_harness(&[42], catalogue)?;
        harness.get_by_role_and_label(Role::TextInput, &field).focus();
        harness.run();
        harness.get_by_role_and_label(Role::TextInput, &field).type_text("9");
        harness.run();
        harness.key_press(egui::Key::Tab);
        harness.run();
        for (side, expected, other) in [
            (TradeSide::Sell, &unavailable, &unknown),
            (TradeSide::Buy, &unknown, &unavailable),
        ] {
            let references = ReferenceApplication::load(support::StatusFor(side), support::Fixed)?;
            harness.state_mut().receive(BackgroundEvent::ReferenceUpdated {
                live: references.snapshot(UexEnvironment::Live),
                ptu: references.snapshot(UexEnvironment::Ptu),
                observed_at: Timestamp::from_seconds(130),
            });
            harness.run();
            check_error(&harness, &field, expected, other);
            assert!(harness.state_mut().manual_mut().take_command().is_none());
        }
        harness.get_by_label(&sell).click();
        harness.run();
        let command = harness.state_mut().manual_mut().take_command().ok_or("Missing side change")?;
        assert!(matches!(&command, ManualCommand::Edit { edits, .. }
            if matches!(edits.as_slice(), [ManualEdit::ChangeKey(key)] if key.side() == TradeSide::Sell)));
        check_error(&harness, &field, &unavailable, &unknown);
        support::result(harness.state_mut(), &command, Err(RepositoryError::Invalid))?;
        harness.run();
        check_error(&harness, &field, &unknown, &unavailable);
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    }
    Ok(())
}

fn check_error(
    harness: &egui_kittest::Harness<'_, ShellState>,
    field: &str,
    expected: &str,
    other: &str,
) {
    let input = harness
        .get_by_role_and_label(Role::TextInput, field)
        .accesskit_node();
    assert_eq!(input.value().as_deref(), Some("9"));
    assert_eq!(input.data().invalid(), Some(Invalid::True));
    let message = harness
        .get_by_role_and_label(Role::Label, expected)
        .accesskit_node();
    assert_eq!(input.data().error_message(), Some(message.locate().0));
    assert_eq!(message.live(), Live::Polite);
    assert!(harness.query_by_label(other).is_none());
}
