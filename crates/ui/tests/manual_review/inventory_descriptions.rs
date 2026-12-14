// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stock and status descriptions in the accessible editor.

use super::support;
use egui_kittest::kittest::Queryable;
use std::error::Error;
use tallyline_ui::api::Catalogue;

#[test]
fn inventory_fields_expose_only_the_current_comparison_and_approval_state()
-> Result<(), Box<dyn Error>> {
    let (review, snapshot) = support::stock_review()?;
    for catalogue in [Catalogue::english()?, Catalogue::german()?] {
        let mut harness = support::reviewed_editor(&catalogue, &review, &snapshot)?;
        let stock = format!("{} 42 (SCU)", catalogue.text("manual.scu_for"));
        let status = format!("{} 42", catalogue.text("manual.status_for"));
        let quantity = support::comparison(&harness, &stock).ok_or("Missing SCU description")?;
        let level = support::comparison(&harness, &status).ok_or("Missing status description")?;
        for (text, reference) in [(&quantity, "0"), (&level, "3")] {
            assert!(
                text.contains(&format!(
                    "{}: {reference}",
                    catalogue.text("manual.reference")
                )),
                "{text}"
            );
            for label in [
                "review.age",
                "review.major",
                "review.unreviewed",
                "review.required",
            ] {
                assert!(
                    text.contains(catalogue.text(label)),
                    "{label} missing from {text}"
                );
            }
            assert!(!text.contains(catalogue.text("review.confirmed")));
        }
        assert!(quantity.contains("100 SCU"), "{quantity}");
        for key in ["review.difference", "review.percentage_unavailable"] {
            assert!(quantity.contains(catalogue.text(key)), "{quantity}");
            assert!(!level.contains(catalogue.text(key)), "{level}");
        }
        harness
            .get_by_role_and_label(egui::Role::TextInput, &stock)
            .focus();
        harness.run();
        harness
            .get_by_role_and_label(egui::Role::TextInput, &stock)
            .set_text_value_accesskit("228");
        harness.run();
        assert_eq!(support::comparison(&harness, &stock), None);
        assert_eq!(support::comparison(&harness, &status), None);
        harness.key_press(egui::Key::Escape);
        harness.run();
        assert_eq!(support::comparison(&harness, &stock), Some(quantity));
        assert_eq!(support::comparison(&harness, &status), Some(level));
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    }
    Ok(())
}
