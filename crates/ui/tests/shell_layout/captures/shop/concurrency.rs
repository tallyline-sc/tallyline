// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard access while the local capture worker is busy.

use super::{AREAS, PREVIEW, commodities, commodity_list, corrected, recovery};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_reference_data::api::model::EndpointData;
use tallyline_ui::api::model::{BackgroundEvent, CaptureInspection};

#[test]
fn shop_focus_survives_location_results_above_it() -> Result<(), String> {
    let mut harness = corrected()?;
    harness
        .state_mut()
        .shell
        .receive(crate::age::cached_references(vec![
            commodity_list(),
            EndpointData::Terminals(vec![recovery::orbituary()]),
        ])?);
    harness.run();
    recovery::activate(&mut harness, "Check location locally");
    let check = harness.state_mut().shell.take_location_check().unwrap();
    harness.key_press(egui::Key::Tab);
    harness.run();
    let before = harness.get_by_label(PREVIEW);
    let (clip, text) =
        crate::control_paint::text_bounds(&harness, PREVIEW).ok_or("missing busy shop action")?;
    assert!(before.is_focused());
    assert!(clip.contains_rect(before.rect()) && clip.contains_rect(text));
    let id = before.accesskit_node().id();
    assert!(before.accesskit_node().is_disabled());
    assert!(harness.get_by_label(AREAS).accesskit_node().is_disabled());
    harness.key_press(egui::Key::Space);
    harness.run();
    assert!(harness.state_mut().shell.take_shop_check().is_none());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::LocationChecked {
            ticket: check.ticket(),
            hints: check.read(|_| Some("Orbituary".into())),
        });
    harness.run();
    harness.get_by_label_contains("Orbituary");
    assert!(!harness.get_by_label(AREAS).accesskit_node().is_disabled());
    let after = harness.get_by_label(PREVIEW);
    crate::control_paint::assert_focused_visible(&harness, &after, PREVIEW)?;
    assert_eq!(after.accesskit_node().id(), id);
    harness.key_press(egui::Key::Space);
    harness.run();
    assert!(harness.state_mut().shell.take_shop_check().is_some());
    harness.run();
    assert!(
        harness
            .get_by_label("Check location locally")
            .accesskit_node()
            .is_disabled()
    );
    Ok(())
}

#[test]
fn preview_waits_for_the_shop_reply_before_replacing_the_image() -> Result<(), String> {
    let mut harness = corrected()?;
    harness.state_mut().shell.receive(commodities()?);
    harness.run();
    recovery::activate(&mut harness, PREVIEW);
    let check = harness.state_mut().shell.take_shop_check().unwrap();
    assert!(harness.get_by_label(AREAS).accesskit_node().is_disabled());
    recovery::activate(&mut harness, AREAS);
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_inspection()
            .is_none()
    );
    harness.get_by_label("Reading the shop locally…");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket: check.ticket(),
            rows: Some(Vec::new().into()),
        });
    harness.run();
    assert!(!harness.get_by_label(AREAS).accesskit_node().is_disabled());
    recovery::activate(&mut harness, AREAS);
    let preview = harness.state_mut().shell.take_capture_inspection().unwrap();
    assert!(matches!(preview.operation, CaptureInspection::Correct(_)));
    assert_ne!(preview.ticket, check.ticket());
    Ok(())
}
