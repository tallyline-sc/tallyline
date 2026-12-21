// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard inspection and release isolation for manual terminal outlines.

#[path = "location.rs"]
mod location;

use super::preview;
use egui::{Key, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::ImageRaster;
use tallyline_ui::api::model::{BackgroundEvent, ManualCommand};
use tallyline_ui::api::{Catalogue, ShellState};
use tallyline_workflows::api::model::ManualPanels;

const COORDINATES: [(&str, u32); 17] = [
    ("header_bottom", 2),
    ("shop_tl_x", 6),
    ("shop_tl_y", 1),
    ("shop_tr_x", 10),
    ("shop_tr_y", 1),
    ("shop_br_x", 11),
    ("shop_br_y", 8),
    ("shop_bl_x", 5),
    ("shop_bl_y", 8),
    ("location_tl_x", 0),
    ("location_tl_y", 1),
    ("location_tr_x", 3),
    ("location_tr_y", 1),
    ("location_br_x", 3),
    ("location_br_y", 6),
    ("location_bl_x", 0),
    ("location_bl_y", 6),
];

fn fill_coordinates(harness: &mut Harness<'_, ShellState>, catalogue: &Catalogue) {
    for (field, value) in COORDINATES {
        harness
            .get_by_role_and_label(
                Role::TextInput,
                catalogue.text(&format!("attachment.{field}")),
            )
            .set_text_value_accesskit(&value.to_string());
        harness.run();
    }
}

fn check_zoom(harness: &mut Harness<'_, ShellState>, catalogue: &Catalogue) {
    let label = |key| catalogue.text(key);
    for (key, size) in [
        ("attachment.shop_alt", [6., 8.]),
        ("attachment.location_alt", [3., 5.]),
    ] {
        let image = harness.get_by_role_and_label(Role::Image, label(key));
        assert_eq!(image.rect().size(), egui::Vec2::from(size));
    }
    for alt in ["attachment.location_alt", "attachment.shop_alt"] {
        let group = harness.get_by_role_and_label(Role::Group, label(alt));
        group.get_by_label(label("attachment.zoom_in")).focus();
        harness.run();
        for action in ["attachment.zoom_out", "attachment.zoom_in"] {
            harness.key_press(Key::Space);
            harness.run();
            assert!(
                harness
                    .get_by_role_and_label(Role::Group, label(alt))
                    .get_by_label(label(action))
                    .is_focused()
            );
        }
    }
}

fn check_renderer_refusal(harness: &mut Harness<'_, ShellState>, catalogue: &Catalogue) {
    let label = |key| catalogue.text(key);
    let available = crate::texture_support::withheld(&harness.ctx);
    harness.run();
    assert!(
        harness
            .query_by_label(label("attachment.inspect_ready"))
            .is_none()
    );
    harness.get_by_label(label("attachment.inspect_display"));
    available.store(true, std::sync::atomic::Ordering::Relaxed);
    harness.run();
    harness.get_by_label(label("attachment.inspect_ready"));
}

fn reject_ambiguous_header(harness: &mut Harness<'_, ShellState>, catalogue: &Catalogue) {
    let label = |key| catalogue.text(key);
    let header = label("attachment.header_bottom");
    harness
        .get_by_role_and_label(Role::TextInput, header)
        .focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("1,000".to_owned()));
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Image, label("attachment.shop_alt"))
            .is_none()
    );
    assert!(
        harness
            .get_by_label(label("attachment.inspect_panels"))
            .accesskit_node()
            .is_disabled()
    );
    let invalid = harness.get_by_role_and_label(Role::TextInput, header);
    assert!(invalid.accesskit_node().data().error_message().is_some());
    assert_eq!(invalid.accesskit_node().value().as_deref(), Some("1,000"));
}

pub(super) fn open(harness: &mut Harness<'_, ShellState>, catalogue: &Catalogue) {
    let label = |key| catalogue.text(key);
    harness
        .get_by_label(label("attachment.open_panels"))
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let path = harness.get_by_role_and_label(Role::TextInput, label("attachment.panel_file"));
    assert!(path.is_focused());
    path.set_text_value_accesskit("private.png");
    harness.run();
    assert!(
        harness
            .query_by_label(label("attachment.confirm_preview"))
            .is_none()
    );
    let run = label("attachment.inspect_panels");
    assert!(harness.get_by_label(run).accesskit_node().is_disabled());
    fill_coordinates(harness, catalogue);
    harness.get_by_label(run).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
}

#[test]
fn keyboard_correction_returns_two_independent_previews_without_replacing_the_attachment() {
    for catalogue in [Catalogue::english().unwrap(), Catalogue::german().unwrap()] {
        let state = preview::prepared(12, 8).unwrap();
        let original = state.manual().selected().unwrap().clone();
        let mut harness = preview::editor(state, &catalogue).unwrap();
        let label = |key| catalogue.text(key);
        harness.run();
        open(&mut harness, &catalogue);
        let run = label("attachment.inspect_panels");
        let Some(ManualCommand::Inspect(request)) = harness.state_mut().manual_mut().take_command()
        else {
            panic!("Expected an explicit inspection")
        };
        let cancel = label("attachment.ignore_panels");
        assert!(
            harness
                .get_by_role_and_label(Role::Button, cancel)
                .is_focused()
        );
        let (ticket, path, selection) = request.into_parts();
        assert_eq!(path, std::path::Path::new("private.png"));
        assert_eq!(
            selection,
            ManualPanels::new(
                [[6, 1], [10, 1], [11, 8], [5, 8]],
                [[0, 1], [3, 1], [3, 6], [0, 6]],
                2,
            )
        );
        let source = ImageRaster::new(12, 10, vec![0xff12_3456; 120]).unwrap();
        let result = selection.preview(&source).unwrap();
        harness
            .state_mut()
            .receive(BackgroundEvent::PanelsInspected {
                ticket,
                result: Ok(Box::new(result)),
            });
        harness.run();
        assert!(harness.get_by_label(run).is_focused());
        check_zoom(&mut harness, &catalogue);
        check_renderer_refusal(&mut harness, &catalogue);
        reject_ambiguous_header(&mut harness, &catalogue);
        harness
            .get_by_label(label("attachment.close_panels"))
            .click();
        harness.run();
        assert!(
            harness
                .get_by_label(label("attachment.open_panels"))
                .is_focused()
        );
        harness.get_by_label(label("attachment.confirm_preview"));
        assert_eq!(harness.state().manual().selected(), Some(&original));
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    }
}

#[test]
fn closing_or_editing_while_waiting_discards_a_late_result_before_a_new_request() {
    use tallyline_ui::api::model::InspectionFailure;

    let mut state = ShellState::default();
    state.receive(BackgroundEvent::ReportsLoaded {
        reports: Vec::new(),
        selected: None,
    });
    let catalogue = Catalogue::english().unwrap();
    let mut harness = preview::editor(state, &catalogue).unwrap();
    let label = |key| catalogue.text(key);
    harness.run();
    harness
        .get_by_label(label("attachment.open_panels"))
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, label("attachment.panel_file"))
        .set_text_value_accesskit("first.png");
    harness.run();
    fill_coordinates(&mut harness, &catalogue);
    let run = label("attachment.inspect_panels");
    harness.get_by_label(run).click();
    harness.run();
    let Some(ManualCommand::Inspect(request)) = harness.state_mut().manual_mut().take_command()
    else {
        panic!("Expected a local inspection without a Draft")
    };
    let (ticket, _, _) = request.into_parts();
    harness.get_by_label(label("attachment.inspect_waiting"));
    harness
        .get_by_role_and_label(Role::TextInput, label("attachment.panel_file"))
        .set_text_value_accesskit("second.png");
    harness.run();
    harness.get_by_label(run).click();
    harness.run();
    let second = harness.state_mut().manual_mut().take_command().unwrap();
    harness
        .state_mut()
        .receive(BackgroundEvent::PanelsInspected {
            ticket,
            result: Err(InspectionFailure::Unavailable),
        });
    harness.run();
    harness.get_by_label(label("attachment.inspect_waiting"));
    harness.state_mut().manual_mut().failed_delivery(second);
    harness.run();
    harness.get_by_label(label("attachment.inspect_unavailable"));
    harness.get_by_label(run).click();
    harness.run();
    let cancelled = harness.state_mut().manual_mut().take_command().unwrap();
    harness
        .get_by_label(label("attachment.ignore_panels"))
        .click();
    harness.run();
    harness.state_mut().manual_mut().failed_delivery(cancelled);
    harness.run();
    assert!(
        harness
            .query_by_label(label("attachment.inspect_unavailable"))
            .is_none()
    );
    harness.get_by_label(run).click();
    harness.run();
    let finishing = harness.state_mut().manual_mut().take_command().unwrap();
    harness
        .get_by_label(label("attachment.ignore_panels"))
        .click_accesskit();
    harness.state_mut().manual_mut().failed_delivery(finishing);
    harness.run();
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    assert!(
        harness
            .query_by_label(label("attachment.inspect_unavailable"))
            .is_none()
    );
    harness.get_by_label(run).click();
    harness.run();
    let last = harness.state_mut().manual_mut().take_command().unwrap();
    harness
        .get_by_label(label("attachment.close_panels"))
        .click();
    harness.run();
    harness
        .get_by_label(label("attachment.open_panels"))
        .click();
    harness.run();
    harness.state_mut().manual_mut().failed_delivery(last);
    harness.run();
    assert!(
        harness
            .query_by_label(label("attachment.inspect_unavailable"))
            .is_none()
    );
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    harness.run();
    let path = harness.get_by_role_and_label(Role::TextInput, label("attachment.panel_file"));
    assert!(path.accesskit_node().value().unwrap_or_default().is_empty());
}
