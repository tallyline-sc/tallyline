// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved amounts retain their alternatives and the regions that supplied them.

use super::super::literal;
use super::{OPEN, STOCK, activate, open_with, originals, reply, request};
use egui::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_workflows::api::model::{FieldMatch, OcrDraft, ReadingIssue};

fn ambiguous(draft: &mut OcrDraft) -> Result<(), String> {
    use tallyline_workflows::api::model::PriceToken;

    originals(draft)?;
    let card = draft
        .pages
        .first_mut()
        .ok_or("page")?
        .cards
        .last_mut()
        .ok_or("excluded")?;
    let FieldMatch::Single(candidate) = &mut card.numbers.price else {
        return Err("price".to_owned());
    };
    candidate.reading = PriceToken::Ambiguous {
        as_read: literal("9123".parse().map_err(|_| "price")?),
        without_glyph: literal("123".parse().map_err(|_| "price")?),
    };
    card.row.price.value = Err(ReadingIssue::Currency);
    Ok(())
}

#[test]
fn masked_and_unloaded_cards_explain_choices_without_changing_the_report() -> Result<(), String> {
    let mut harness = open_with(ambiguous)?;
    activate(&mut harness, OPEN);
    let stock = harness.get_by_label(STOCK);
    assert_eq!(
        stock.accesskit_node().data().description(),
        Some("Recognition confidence not assessed. Check the original.")
    );
    activate(&mut harness, "Next original card");
    let price = "Price (aUEC/SCU) · Check the currency symbol";
    let missing = "Quantity (SCU) · No reading";
    for loaded in [false, true] {
        if loaded {
            let first = request(&mut harness, "Show masked page 1")?;
            harness.state_mut().shell.receive(reply(first)?);
            harness.run();
            harness.get_by_role_and_label(Role::Button, price);
        }
        let field = harness.get_by_label(price);
        let text = field
            .accesskit_node()
            .data()
            .description()
            .ok_or("price alternatives")?;
        assert!(
            text.contains("Compare the possible readings.") && text.contains("9,123 · 123"),
            "{text}"
        );
        field.focus();
        harness.run();
        crate::control_paint::assert_focused_visible(
            &harness,
            &harness.get_by_label(price),
            price,
        )?;
        assert!(
            crate::symbol_paint::find(harness.output(), tallyline_egui::symbols::ARROW_FORK)
                .is_some()
        );
        let stock = harness.get_by_label(missing);
        assert_eq!(
            stock.accesskit_node().data().description(),
            Some("Correction required. Check the original.")
        );
        stock.focus();
        harness.run();
        assert!(
            crate::symbol_paint::find(harness.output(), tallyline_egui::symbols::EDIT).is_some()
        );
    }
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

fn repeated(draft: &mut OcrDraft) -> Result<(), String> {
    originals(draft)?;
    let card = draft
        .pages
        .first_mut()
        .ok_or("page")?
        .cards
        .first_mut()
        .ok_or("card")?;
    let FieldMatch::Single(candidate) = &card.numbers.quantity else {
        return Err("quantity".to_owned());
    };
    let mut second = candidate.clone();
    second.line += 1;
    let mut last = candidate.clone();
    last.line += 2;
    last.reading.reading = literal("20".parse().map_err(|_| "stock")?);
    card.numbers.quantity = FieldMatch::Ambiguous(vec![candidate.clone(), second, last]);
    let region = *card.row.quantity.regions.first().ok_or("region")?;
    card.row.quantity.regions.extend([region, region]);
    card.row.quantity.value = Err(ReadingIssue::Multiple);
    Ok(())
}

#[test]
fn repeated_amounts_remain_linked_to_every_original_area() -> Result<(), String> {
    let mut harness = open_with(repeated)?;
    activate(&mut harness, OPEN);
    let quantity = "Quantity (SCU) · Multiple readings";
    let field = harness.get_by_label(quantity);
    let text = field
        .accesskit_node()
        .data()
        .description()
        .ok_or("quantities")?;
    for label in ["Area 1 of 3 · 0", "Area 2 of 3 · 0", "Area 3 of 3 · 20"] {
        assert!(text.contains(label), "{text}");
    }
    let first = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(first)?);
    harness.run();
    harness.get_by_label(quantity).focus();
    harness.run();
    let last = harness.get_by_role_and_label(Role::Button, "View area 3 of 3");
    assert_eq!(
        last.accesskit_node().data().description(),
        Some("Area 3 of 3 · 20")
    );
    Ok(())
}
