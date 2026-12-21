// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal choices for two images of a shared location.

use super::{CLEAR, OLD, PIN, activate, pair, read, read_unselected, recovery};
use egui_kittest::kittest::Queryable;
use tallyline_reference_data::api::model::{EndpointData, Terminal};
use tallyline_shared_kernel::api::model::{TerminalId, Timestamp};
use tallyline_ui::api::model::BackgroundEvent;

#[test]
fn one_uncertain_location_requires_a_choice_before_comparison() -> Result<(), String> {
    let mut harness = pair(egui::vec2(800., 640.))?;
    read_unselected(&mut harness, "¤9,200/SCU", None)?;
    assert!(harness.query_by_label(PIN).is_none());
    harness.get_by_label("Too little current data to compare this assortment.");
    activate(&mut harness, "Orbituary · UEX ID 3");
    activate(&mut harness, PIN);
    harness.get_by_label(CLEAR);
    activate(&mut harness, "Clear terminal choice");
    assert!(harness.get_by_label("Orbituary · UEX ID 3").is_focused());
    assert!(harness.query_by_label(CLEAR).is_none());
    assert!(harness.query_by_label(PIN).is_none());
    assert!(harness.state().commands.is_empty());
    assert!(
        harness
            .state_mut()
            .shell
            .manual_mut()
            .take_command()
            .is_none()
    );
    Ok(())
}

#[test]
fn shared_names_require_matching_ids_and_keep_keyboard_focus_across_pages() -> Result<(), String> {
    let mut harness = pair(egui::vec2(800., 640.))?;
    let terminals = (3..=11)
        .map(|n| Terminal::new(TerminalId(n), recovery::orbituary().text().clone(), true))
        .collect();
    harness
        .state_mut()
        .shell
        .receive(crate::age::cached_references(vec![
            EndpointData::Terminals(terminals),
            super::super::commodity_list(),
        ])?);
    harness.run();
    read(&mut harness, "¤9,200/SCU")?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read_unselected(&mut harness, "¤9,300/SCU", None)?;
    activate(&mut harness, "Next terminals");
    let last = "Orbituary · UEX ID 11";
    assert!(harness.get_by_label(last).is_focused());
    activate(&mut harness, last);
    let price = "Price (aUEC/SCU) · 9,300";
    harness.get_by_label(price).focus();
    harness.run();
    assert!(harness.query_by_label(OLD).is_none());
    activate(&mut harness, "Previous terminals");
    harness.get_by_label("Selected terminal · Orbituary · UEX ID 11");
    activate(&mut harness, "Clear terminal choice");
    assert!(harness.get_by_label("Orbituary · UEX ID 3").is_focused());
    activate(&mut harness, "Orbituary · UEX ID 3");
    harness.get_by_label(price).focus();
    harness.run();
    harness.get_by_label(OLD);
    activate(&mut harness, "Orbituary · UEX ID 4");
    assert!(harness.query_by_label(OLD).is_none());
    harness.get_by_label(CLEAR);
    Ok(())
}

#[test]
fn a_late_assortment_cannot_reopen_a_choice_after_a_price_or_catalogue_refresh()
-> Result<(), String> {
    let mut harness = pair(egui::vec2(800., 640.))?;
    super::super::correct(&mut harness)?;
    let shop = super::request_shop(&mut harness)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::ShopChecked {
        ticket: shop.ticket(),
        rows: shop.read(&mut recovery::CorrectedShop("¤9,200/SCU")),
    });
    let pending = shell.take_shop_terminal_check().ok_or("terminal check")?;
    shell.receive(super::super::commodities()?);
    shell.receive(pending.assess(Timestamp::from_seconds(120)));
    harness.run();
    assert!(harness.query_by_label(PIN).is_none());
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Button, "Orbituary · UEX ID 3")
            .is_none()
    );
    assert!(
        harness
            .state_mut()
            .shell
            .take_shop_terminal_check()
            .is_none()
    );
    Ok(())
}
