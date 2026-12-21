// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Image evidence for available cargo sizes in two local previews.

use super::{PIN, activate, pair, read, read_with_sizes, recovery};
use egui_kittest::kittest::Queryable;
use tallyline_shared_kernel::api::model::ContainerSize;

#[test]
fn size_comparison_keeps_both_strips_and_leaves_uncorroborated_digits_open() -> Result<(), String> {
    let mut harness = pair(egui::vec2(800., 640.))?;
    read_with_sizes(&mut harness, "¤9,200/SCU", Some(&ContainerSize::ALL[3..]))?;
    harness
        .get_by_label("Cargo sizes (SCU) · 8, 16, 24, 32")
        .focus();
    harness.run();
    let first = recovery::detail_texture(&harness)?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,200/SCU")?;
    harness.get_by_label("Quantity (SCU) · 0").focus();
    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();
    assert!(
        harness
            .get_by_label("Cargo sizes (SCU) · Uncertain")
            .is_focused()
    );
    let current = recovery::detail_texture(&harness)?;
    assert_ne!(first, current);
    assert!(
        harness
            .query_by_label("The readings differ. Neither value is confirmed.")
            .is_none()
    );
    activate(&mut harness, "Image 1 · Cargo sizes (SCU) · 8, 16, 24, 32");
    assert_eq!(first, recovery::detail_texture(&harness)?);
    activate(&mut harness, "Image 2 · Cargo sizes (SCU) · Uncertain");
    assert_eq!(current, recovery::detail_texture(&harness)?);
    Ok(())
}

#[test]
fn different_size_sets_leave_both_sources_available() -> Result<(), String> {
    let mut harness = pair(egui::vec2(800., 640.))?;
    read_with_sizes(&mut harness, "¤9,200/SCU", Some(&ContainerSize::ALL[3..]))?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read_with_sizes(&mut harness, "¤9,200/SCU", Some(&ContainerSize::ALL[..5]))?;
    let field = "Cargo sizes (SCU) · 1, 2, 4, 8, 16";
    harness.get_by_label(field).focus();
    harness.run();
    harness.get_by_label("The readings differ. Neither value is confirmed.");
    let current = recovery::detail_texture(&harness)?;
    harness.key_press(egui::Key::Enter);
    harness.run();
    for label in [
        "Image 2 · Cargo sizes (SCU) · 1, 2, 4, 8, 16",
        "Image 1 · Cargo sizes (SCU) · 8, 16, 24, 32",
    ] {
        harness.key_press(egui::Key::Tab);
        harness.run();
        assert!(harness.get_by_label(label).is_focused());
    }
    harness.key_press(egui::Key::Space);
    harness.run();
    assert_ne!(current, recovery::detail_texture(&harness)?);
    activate(&mut harness, "Back to field");
    assert!(harness.get_by_label(field).is_focused());
    Ok(())
}
