// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Working values and source details on the grouped shop comparison.

use super::super::recovery::detail_texture;
use super::{PREVIEW, activate, comparison, request};
use crate::Fixture;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_ui::api::model::BackgroundEvent;

#[test]
fn focusing_a_choice_reveals_its_own_original_before_selection() -> Result<(), String> {
    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label("Price (aUEC/SCU) · 9,300").focus();
    harness.run();
    let current = detail_texture(&harness)?;
    let first = "Choose · Image 1 · Agricium (42) · Price · 9,200 aUEC/SCU";
    let second = "Choose · Image 2 · Agricium (42) · Price · 9,300 aUEC/SCU";
    harness.get_by_label(first).focus();
    harness.run();
    let original = detail_texture(&harness)?;
    assert_ne!(original, current);
    let button = harness.get_by_label(first).rect();
    let detail = harness.get_by_label("Field detail").rect();
    assert!(
        button.top() >= 0. && detail.bottom() <= 320.,
        "{button:?} {detail:?}"
    );
    assert!(
        harness
            .query_by_label_contains("Clear selection ·")
            .is_none()
    );
    activate(&mut harness, first);
    assert_eq!(detail_texture(&harness)?, original);
    harness.get_by_label(second).focus();
    harness.run();
    assert_eq!(detail_texture(&harness)?, current);
    let stock = "Choose · Image 2 · Agricium (42) · Stock · 0 SCU";
    harness.get_by_label(stock).focus();
    harness.run();
    assert!(harness.get_by_label(stock).is_focused());
    assert_eq!(detail_texture(&harness)?, current);
    harness.key_press(egui::Key::Space);
    harness.run();
    harness.get_by_label("Clear selection · Image 2 · Agricium (42) · Stock · 0 SCU");
    harness
        .get_by_label("Working price · Agricium (42) (aUEC/SCU)")
        .focus();
    harness.run();
    assert_eq!(detail_texture(&harness)?, original);
    harness
        .get_by_label("Working stock · Agricium (42) (SCU)")
        .focus();
    harness.run();
    assert_eq!(detail_texture(&harness)?, current);
    Ok(())
}

#[test]
fn price_and_stock_choices_stay_independent_and_local_to_the_same_images() -> Result<(), String> {
    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    let price = "Image 1 · Agricium (42) · Price · 9,200 aUEC/SCU";
    let other = "Image 2 · Agricium (42) · Price · 9,300 aUEC/SCU";
    let stock = "Image 2 · Agricium (42) · Stock · 0 SCU";
    let chosen = |field| format!("Clear selection · {field}");
    harness.get_by_label("Prices differ. Compare the original cards before choosing.");
    assert!(
        harness
            .query_by_label_contains("Clear selection ·")
            .is_none()
    );
    activate(&mut harness, &format!("Choose · {price}"));
    assert!(harness.get_by_label(&chosen(price)).is_focused());
    activate(&mut harness, &format!("Choose · {stock}"));
    activate(&mut harness, &format!("Choose · {other}"));
    harness.get_by_label(&format!("Choose · {price}"));
    harness.get_by_label(&chosen(stock));
    assert!(harness.get_by_label(&chosen(other)).is_focused());
    harness.key_press(egui::Key::Space);
    harness.run();
    assert!(
        harness
            .get_by_label(&format!("Choose · {other}"))
            .is_focused()
    );
    activate(&mut harness, "Hide combined readings");
    assert!(harness.query_by_label(&chosen(stock)).is_none());
    activate(&mut harness, PREVIEW);
    harness.get_by_label(&chosen(stock));
    assert!(harness.state_mut().shell.take_shop_group_check().is_none());
    activate(&mut harness, "Clear terminal choice");
    activate(&mut harness, "Orbituary · UEX ID 3");
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(&format!("Choose · {stock}"));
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
fn a_local_correction_preserves_the_original_and_cancelling_restores_the_choice()
-> Result<(), String> {
    use super::deviations::describe as reference;
    use egui::{Key, Modifiers, Role, accesskit::Invalid};

    let mut harness = comparison()?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(
            tallyline_ui::api::model::GameWitnessView::default(),
        ));
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    let price = "Working price · Agricium (42) (aUEC/SCU)";
    let stock = "Working stock · Agricium (42) (SCU)";
    let error = "Invalid price for commodity 42. Enter an amount greater than zero.";
    let selected = "Clear selection · Image 1 · Agricium (42) · Price · 9,200 aUEC/SCU";
    let choose = "Choose · Image 1 · Agricium (42) · Price · 9,200 aUEC/SCU";
    let value = |h: &Harness<'_, Fixture>, label: &str| {
        h.get_by_role_and_label(Role::TextInput, label)
            .accesskit_node()
            .value()
            .unwrap_or_default()
    };
    assert_eq!(value(&harness, price), "");
    activate(&mut harness, choose);
    assert_eq!(value(&harness, price), "9200");
    assert_eq!(
        reference(&harness, price).as_deref(),
        Some("No reference value")
    );
    let replace = |h: &mut Harness<'_, Fixture>, label: &str, text: &str, key| {
        h.get_by_role_and_label(Role::TextInput, label).focus();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.run();
        h.get_by_role_and_label(Role::TextInput, label)
            .type_text(text);
        h.run();
        if key == Key::Enter {
            assert_eq!(reference(h, label), None);
        }
        h.key_press(key);
        h.run();
    };
    replace(&mut harness, price, "0", Key::Tab);
    let input = harness
        .get_by_role_and_label(Role::TextInput, price)
        .accesskit_node();
    let notice = harness
        .get_by_role_and_label(Role::Label, error)
        .accesskit_node();
    assert_eq!(input.data().invalid(), Some(Invalid::True));
    assert!(input.data().description().is_none());
    assert_eq!(input.data().error_message(), Some(notice.locate().0));
    assert_eq!(value(&harness, price), "0");
    assert!(
        harness
            .get_by_label("Save local draft")
            .accesskit_node()
            .is_disabled()
    );
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    assert!(
        harness
            .get_by_label(selected)
            .accesskit_node()
            .is_disabled()
    );
    harness
        .get_by_role_and_label(Role::TextInput, price)
        .focus();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(value(&harness, price), "9200");
    assert!(harness.query_by_label(error).is_none());
    assert_eq!(
        reference(&harness, price).as_deref(),
        Some("No reference value")
    );
    assert!(
        !harness
            .get_by_label(selected)
            .accesskit_node()
            .is_disabled()
    );
    replace(&mut harness, price, "9250.5", Key::Enter);
    replace(&mut harness, stock, "0", Key::Tab);
    harness.get_by_label(choose);
    harness.get_by_label("Price · 9,200 aUEC/SCU");
    harness.get_by_label("Price · 9,300 aUEC/SCU");
    replace(&mut harness, price, "8", Key::Escape);
    assert_eq!(value(&harness, price), "9250.5");
    assert_eq!(value(&harness, stock), "0");
    replace(&mut harness, price, "9250.50", Key::Tab);
    replace(&mut harness, stock, "0.0", Key::Tab);
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let translated = |key| {
        crate::translation::german(
            include_str!("../../../../languages/de-DE/review.ftl"),
            key,
            &[("name", "Agricium (42)")],
        )
        .unwrap()
    };
    let price = format!("{} (aUEC/SCU)", translated("review-working_price"));
    let stock = format!("{} (SCU)", translated("review-working_stock"));
    assert_eq!(value(&harness, &price), "9250,5");
    let none = crate::translation::german(
        include_str!("../../../../languages/de-DE/manual.ftl"),
        "manual-no_reference",
        &[],
    )
    .ok_or("missing German reference label")?;
    assert_eq!(reference(&harness, &price), Some(none));
    assert_eq!(value(&harness, &stock), "0");
    replace(&mut harness, &price, "9250,75", Key::Enter);
    replace(&mut harness, &price, "8", Key::Escape);
    assert_eq!(value(&harness, &price), "9250,75");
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
