// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commodity-specific reference actions in the manual editor.

use super::{support, translation};
use egui::{Key, Role};
use egui_kittest::kittest::Queryable;
use tallyline_reporting::api::ManualEdit;
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::ManualCommand;

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_17_q_automated_r_ui_17a_q_tree__takeover_names_and_edits_only_the_chosen_commodity() {
    let german = ["42", "77"].map(|id| {
        translation::german(
            include_str!("../../../languages/de-DE/manual.ftl"),
            "manual-takeover_commodity",
            &[("commodity", id)],
        )
        .expect("German takeover label")
    });
    for (catalogue, order, labels) in [
        (
            Catalogue::english().expect("English catalogue"),
            [42, 77],
            [
                "Take over UEX values for commodity 42",
                "Take over UEX values for commodity 77",
            ],
        ),
        (
            Catalogue::german().expect("German catalogue"),
            [77, 42],
            german.each_ref().map(String::as_str),
        ),
    ] {
        for (commodity, label) in [42, 77].into_iter().zip(labels) {
            let mut harness =
                support::localised_harness(&order, catalogue.clone()).expect("two reference rows");
            let row = harness
                .state()
                .manual()
                .selected()
                .expect("saved Draft")
                .rows()
                .iter()
                .find(|row| row.commodity() == CommodityId(commodity))
                .expect("requested commodity")
                .id();
            harness.get_by_role_and_label(Role::Button, label).focus();
            harness.run();
            assert!(harness.get_by_label(label).is_focused());
            assert!(harness.state_mut().manual_mut().take_command().is_none());
            harness.key_press(Key::Enter);
            harness.run();
            let command = harness.state_mut().manual_mut().take_command();
            assert!(matches!(command,
                Some(ManualCommand::Edit { edits, .. })
                    if matches!(edits.as_slice(), [ManualEdit::TakeOver(actual)] if *actual == row)
            ));
            assert!(harness.state_mut().manual_mut().take_command().is_none());
        }
    }
}
