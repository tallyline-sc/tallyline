// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard traversal of applied values in the local comparison.

use super::{FIRST, PRICE, STOCK, ZERO, activate, preview, terminal};
use crate::Fixture;
use egui::{Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

fn worksheet() -> Result<Harness<'static, Fixture>, Box<dyn std::error::Error>> {
    let mut harness = super::super::pair(egui::vec2(800., 640.))?;
    harness.state_mut().shell.receive(terminal()?);
    preview(&mut harness)?;
    activate(&mut harness, FIRST);
    activate(&mut harness, ZERO);
    Ok(harness)
}

fn focused(harness: &Harness<'_, Fixture>, field: &str) {
    let input = harness.get_by_role_and_label(Role::TextInput, field);
    assert!(input.is_focused(), "{field}");
    let target = input.rect();
    let detail = harness.get_by_label("Field detail").rect();
    assert!(
        target.top() >= 0. && target.bottom() <= 320. && detail.bottom() <= 320.,
        "{target:?} {detail:?}"
    );
}

#[test]
fn shortcuts_wrap_in_field_order_and_reveal_the_original_at_double_scale()
-> Result<(), Box<dyn std::error::Error>> {
    use super::super::super::super::recovery::detail_texture;

    let mut harness = worksheet()?;
    let stock = detail_texture(&harness)?;
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F8);
    harness.run();
    focused(&harness, STOCK);
    assert_eq!(detail_texture(&harness)?, stock);
    harness.key_press(Key::F8);
    harness.run();
    focused(&harness, PRICE);
    let price = detail_texture(&harness)?;
    assert_ne!(price, stock);
    harness.key_press(Key::F8);
    harness.run();
    focused(&harness, STOCK);
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F8);
    harness.run();
    focused(&harness, PRICE);
    assert_eq!(detail_texture(&harness)?, price);
    assert!(
        harness
            .state_mut()
            .shell
            .manual_mut()
            .take_command()
            .is_none()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn traversal_waits_for_an_unapplied_edit_and_skips_equal_or_unselected_fields()
-> Result<(), Box<dyn std::error::Error>> {
    let mut harness = worksheet()?;
    harness.key_press(Key::F8);
    harness.run();
    focused(&harness, PRICE);
    let remaining = "Working values · Major deviations 0 · Minor deviations 1";
    for text in ["0", "8000"] {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
        harness.run();
        harness.get_by_label(PRICE).type_text(text);
        harness.run();
        harness.get_by_label(remaining);
        harness.key_press(Key::F8);
        harness.run();
        assert!(harness.get_by_label(PRICE).is_focused());
        harness.get_by_label("Clear selection · Image 1 · Agricium (42) · Price · 9,200 aUEC/SCU");
    }
    harness.key_press(Key::Enter);
    harness.run();
    harness.get_by_label(remaining);
    harness.get_by_label(FIRST);
    harness.key_press(Key::F8);
    harness.run();
    focused(&harness, STOCK);
    let clear = "Clear selection · Image 2 · Agricium (42) · Stock · 0 SCU";
    activate(&mut harness, clear);
    assert!(
        harness
            .query_by_label_contains("Working values ·")
            .is_none()
    );
    harness.key_press(Key::F8);
    harness.run();
    assert!(harness.get_by_label(ZERO).is_focused());
    Ok(())
}

#[test]
fn pasting_and_pressing_previous_together_cannot_write_into_another_field()
-> Result<(), Box<dyn std::error::Error>> {
    let mut harness = worksheet()?;
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F8);
    harness.run();
    focused(&harness, STOCK);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run();
    harness.input_mut().events.extend([
        egui::Event::Paste("67".into()),
        egui::Event::Key {
            key: Key::F8,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        },
    ]);
    harness.run();
    assert!(harness.get_by_label(STOCK).is_focused());
    assert_eq!(
        harness
            .get_by_label(STOCK)
            .accesskit_node()
            .value()
            .as_deref(),
        Some("67")
    );
    assert_eq!(
        harness
            .get_by_label(PRICE)
            .accesskit_node()
            .value()
            .as_deref(),
        Some("9200")
    );
    harness.key_press(Key::Escape);
    harness.run();
    harness.get_by_label("Working values · Major deviations 0 · Minor deviations 2");
    Ok(())
}

#[test]
fn the_summary_buttons_continue_from_the_last_field_across_a_language_change()
-> Result<(), Box<dyn std::error::Error>> {
    use tallyline_ui::api::model::BackgroundEvent;
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

    let mut harness = worksheet()?;
    let next = "Next deviation (F8)";
    let summary = harness.get_by_label("Working values · Major deviations 0 · Minor deviations 2");
    assert_eq!(
        summary.accesskit_node().data().live(),
        Some(egui::accesskit::Live::Polite)
    );
    for field in [PRICE, STOCK] {
        harness.get_by_label(next).focus();
        harness.run();
        let button = harness.get_by_label(next);
        let bounds = button.rect();
        assert!(bounds.top() >= 0. && bounds.bottom() <= 320., "{bounds:?}");
        button.click();
        harness.run();
        focused(&harness, field);
    }
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let translated = |key, args: &[(&str, &str)]| {
        crate::translation::german(
            include_str!("../../../../languages/de-DE/review.ftl"),
            key,
            args,
        )
        .unwrap()
    };
    harness.get_by_label(&translated(
        "review-working_deviations",
        &[("major", "0"), ("minor", "2")],
    ));
    activate(&mut harness, &translated("review-previous_deviation", &[]));
    let label = translated("review-working_price", &[("name", "Agricium (42)")]);
    assert!(
        harness
            .get_by_label(&format!("{label} (aUEC/SCU)"))
            .is_focused()
    );
    Ok(())
}

#[test]
fn shortcuts_respect_popups_and_bring_a_single_scrolled_away_field_back()
-> Result<(), Box<dyn std::error::Error>> {
    let mut harness = worksheet()?;
    activate(
        &mut harness,
        "Clear selection · Image 2 · Agricium (42) · Stock · 0 SCU",
    );
    activate(&mut harness, "Help");
    harness.get_by_label("About");
    harness.key_press(Key::F8);
    harness.run();
    harness.get_by_label("About");
    assert!(!harness.get_by_label(PRICE).is_focused());
    harness.key_press(Key::Escape);
    harness.run();
    harness.key_press_modifiers(Modifiers::ALT, Key::F8);
    harness.run();
    assert!(harness.get_by_label("Help").is_focused());
    harness.key_press(Key::F8);
    harness.run();
    focused(&harness, PRICE);
    harness
        .get_by_label("Hide combined readings")
        .scroll_to_me();
    harness.run();
    let input = harness.get_by_label(PRICE);
    assert!(input.is_focused());
    assert!(input.rect().bottom() > 320., "{:?}", input.rect());
    harness.key_press(Key::F8);
    harness.run();
    focused(&harness, PRICE);
    Ok(())
}
