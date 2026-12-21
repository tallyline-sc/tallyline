// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A name choice belongs to the displayed card and never confirms a report.

use super::{PREVIEW, recovery};
use crate::Fixture;
use egui::{Key, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tallyline_reference_data::api::model::{Commodity, CommodityAverages, EndpointData};
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_ui::api::model::BackgroundEvent;

pub(super) const UNDECIDED: &str = "Commodity · Uncertain commodity";
pub(super) const FIRST: &str = "Agricium · UEX ID 42";
pub(super) const SECOND: &str = "Agricium · UEX ID 84";

pub(super) fn catalogue() -> EndpointData {
    let goods = [(42, "AGRI"), (84, "AGRX")].map(|(id, code)| {
        Commodity::new(
            CommodityId(id),
            "Agricium",
            code,
            true,
            CommodityAverages::default(),
        )
    });
    EndpointData::Commodities(Vec::from(goods))
}

fn ambiguous() -> Result<Harness<'static, Fixture>, String> {
    preview(catalogue())
}

fn preview(goods: EndpointData) -> Result<Harness<'static, Fixture>, String> {
    let mut harness = super::corrected()?;
    harness
        .state_mut()
        .shell
        .receive(crate::age::cached_event(goods)?);
    harness.run();
    recovery::activate(&mut harness, PREVIEW);
    let shop = harness.state_mut().shell.take_shop_check().ok_or("shop")?;
    let ticket = shop.ticket();
    let rows = shop.read(&mut recovery::CorrectedShop("¤9,200/SCU"));
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked { ticket, rows });
    harness.run();
    harness.get_by_label(UNDECIDED).focus();
    harness.run();
    Ok(harness)
}

#[test]
fn an_unmatched_card_can_be_excluded_and_reopened_without_a_substitute() -> Result<(), String> {
    let absent = Commodity::new(
        CommodityId(23),
        "Gold",
        "GOLD",
        true,
        CommodityAverages::default(),
    );
    let mut harness = preview(EndpointData::Commodities(vec![absent]))?;
    assert!(harness.query_by_label("Gold · UEX ID 23").is_none());
    recovery::activate(&mut harness, "Exclude from comparison");
    harness.get_by_label("Commodity · Excluded from comparison");
    recovery::activate(&mut harness, "Clear choice");
    harness.get_by_label(UNDECIDED);
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn long_lists_keep_later_candidates_reachable_without_deciding() -> Result<(), String> {
    let goods = (1..=9)
        .map(|id| {
            Commodity::new(
                CommodityId(id),
                "Agricium",
                &format!("AG{id}"),
                true,
                CommodityAverages::default(),
            )
        })
        .collect();
    let mut harness = preview(EndpointData::Commodities(goods))?;
    let last = "Agricium · UEX ID 9";
    assert!(harness.query_by_label(last).is_none());
    recovery::activate(&mut harness, "Next commodity choices");
    assert!(harness.get_by_label(last).is_focused());
    harness.get_by_label(UNDECIDED);
    recovery::activate(&mut harness, "Previous commodity choices");
    assert!(harness.get_by_label("Agricium · UEX ID 1").is_focused());
    recovery::activate(&mut harness, "Next commodity choices");
    harness.key_press(Key::Enter);
    harness.run();
    assert!(
        harness
            .get_by_label("Commodity · Agricium · UEX ID 9")
            .is_focused()
    );
    Ok(())
}

#[test]
fn same_spelling_requires_an_explicit_id_and_does_not_change_the_report() -> Result<(), String> {
    let mut harness = ambiguous()?;
    let original = recovery::detail_texture(&harness)?;
    harness.get_by_label("Choose a commodity for this preview or exclude this row.");
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.get_by_label("Back to field").is_focused());
    for id in [FIRST, SECOND] {
        harness.key_press(Key::Tab);
        harness.run();
        assert!(harness.get_by_role_and_label(Role::Button, id).is_focused());
        harness.get_by_label(UNDECIDED);
    }
    harness.key_press(Key::Space);
    harness.run();
    harness.get_by_label("Commodity · Agricium · UEX ID 84");
    harness.get_by_label("Price (aUEC/SCU) · 9,200");
    assert_eq!(original, recovery::detail_texture(&harness)?);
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
fn exclusion_is_reversible_and_a_language_switch_keeps_the_focused_identity() -> Result<(), String>
{
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

    let mut harness = ambiguous()?;
    recovery::activate(&mut harness, "Exclude from comparison");
    assert!(
        harness
            .get_by_label("Commodity · Excluded from comparison")
            .is_focused()
    );
    recovery::activate(&mut harness, "Clear choice");
    assert!(harness.get_by_label(UNDECIDED).is_focused());
    recovery::activate(&mut harness, FIRST);
    harness.get_by_label(SECOND).focus();
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let queue = include_str!("../../../../languages/de-DE/queue.ftl");
    let de = tallyline_ui::api::Catalogue::german().unwrap();
    let candidate = |id| {
        crate::translation::german(
            queue,
            "queue-shop_candidate",
            &[("name", "Agricium"), ("id", id)],
        )
        .unwrap()
    };
    let title = |value: &str| {
        crate::translation::german(queue, "queue-shop_commodity", &[("value", value)]).unwrap()
    };
    assert!(
        harness
            .get_by_role_and_label(Role::Button, &candidate("84"))
            .is_focused()
    );
    harness.get_by_label(&title(&candidate("42")));
    harness.get_by_label(de.text("queue.shop_pick"));
    recovery::activate(&mut harness, de.text("queue.shop_reopen"));
    recovery::activate(&mut harness, de.text("queue.shop_exclude"));
    harness.get_by_label(&title(de.text("queue.shop_excluded")));
    harness.state_mut().shell.receive(super::commodities()?);
    harness.run();
    assert!(harness.query_by_label(de.text("queue.shop_pick")).is_none());
    Ok(())
}
