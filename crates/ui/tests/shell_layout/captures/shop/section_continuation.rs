// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Section inheritance across measured shop tracks in the queue.

use super::recovery;
use crate::Fixture;
use egui::TextureId;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::ops::Range;
use tallyline_shared_kernel::api::model::ImageRaster;
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::ShopDetector;
use tallyline_workflows::api::model::{LayoutRefusal, ShopLines};

const HALF: usize = 122;
const SECOND_PRICE: &str = "Price (aUEC/SCU) · 9,300";

struct SectionContinuation(&'static str);

impl ShopDetector for SectionContinuation {
    fn read_shop(
        &mut self,
        shop: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        recovery::CorrectedShop("¤9,300/SCU").read_card(shop, lines)?;
        lines.observe(
            self.0,
            [[20., 260.], [165., 260.], [165., 274.], [20., 274.]],
        )
    }
}

struct PartialName(&'static str);

impl ShopDetector for PartialName {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        lines.observe(
            "IN STOCK x",
            [[20., 46.], [125., 46.], [125., 60.], [20., 60.]],
        )?;
        lines.observe(
            self.0,
            [[110., 127.], [200., 127.], [200., 141.], [110., 141.]],
        )?;
        lines.observe(
            "¤9,300/SCU",
            [[425., 172.], [515., 172.], [515., 186.], [425., 186.]],
        )
    }
}

#[test]
fn ambiguity_on_partial_cards_has_no_row_to_choose() -> Result<(), String> {
    let mut harness = super::pair_with(egui::vec2(1600., 2400.), super::super::names::catalogue())?;
    for half in 0..2 {
        let raster = recovery::edge_raster(half * HALF..(half + 1) * HALF)?;
        read_raster(&mut harness, &raster, &mut PartialName("Agricium"))?;
        if half == 0 {
            recovery::activate(&mut harness, super::PIN);
            recovery::activate(&mut harness, "Next image");
        }
    }
    harness.get_by_label("Check the spelling of an uncertain commodity name.");
    assert!(
        harness
            .query_by_label_contains("Only partly visible")
            .is_none()
    );
    assert!(harness.query_by_label(super::super::names::FIRST).is_none());
    Ok(())
}

fn partial_pair(name: &'static str) -> Result<Harness<'static, Fixture>, String> {
    let mut harness = super::pair(egui::vec2(1600., 2400.))?;
    let read = |harness: &mut Harness<'_, Fixture>, thumb, name| {
        let raster = recovery::edge_raster(thumb)?;
        read_raster(harness, &raster, &mut PartialName(name))
    };
    read(&mut harness, 0..HALF, "Agricium")?;
    recovery::activate(&mut harness, super::PIN);
    recovery::activate(&mut harness, "Next image");
    read(&mut harness, HALF..2 * HALF, name)?;
    Ok(harness)
}

#[test]
fn two_partial_cards_keep_one_hint_and_no_values_even_with_a_continuous_track() -> Result<(), String>
{
    let mut harness = partial_pair("Agricium")?;
    let hint = "Only partly visible · Agricium (42)";
    harness.get_by_label(hint);
    assert!(harness.query_by_label(SECOND_PRICE).is_none());
    assert!(harness.query_by_label("Field detail").is_none());
    recovery::activate(&mut harness, super::CLEAR);
    assert!(harness.query_by_label(hint).is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_comparison_never_displays_unrecognised_edge_text() -> Result<(), String> {
    let harness = partial_pair("READER_PRIVATE")?;
    harness.get_by_label("A name is unclear. Tallyline cannot tell which goods are absent.");
    assert!(harness.query_by_label_contains("READER_PRIVATE").is_none());
    Ok(())
}

fn read_page(
    harness: &mut Harness<'_, Fixture>,
    thumb: Range<usize>,
    detector: &mut impl ShopDetector,
) -> Result<(), String> {
    let raster = recovery::raster_with_scroll(Some(thumb))?;
    read_raster(harness, &raster, detector)
}

fn read_raster(
    harness: &mut Harness<'_, Fixture>,
    raster: &ImageRaster,
    detector: &mut impl ShopDetector,
) -> Result<(), String> {
    super::super::correct_raster(harness, raster)?;
    let check = super::request_shop(harness)?;
    let ticket = check.ticket();
    let rows = check.read(detector).ok_or("missing shop reading")?;
    let clear_side = rows.side().is_some();
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::ShopChecked {
        ticket,
        rows: Some(rows),
    });
    harness.run();
    super::assess(harness)?;
    if clear_side {
        super::activate(harness, "Orbituary · UEX ID 3");
    }
    Ok(())
}

#[test]
fn no_demand_alone_does_not_offer_an_unavailable_comparison() -> Result<(), String> {
    let mut harness = super::pair(egui::vec2(1600., 2400.))?;
    read_page(
        &mut harness,
        HALF..2 * HALF,
        &mut SectionContinuation("NO DEMAND +"),
    )?;
    let status = harness.get_by_label(
        "The trade side is unclear. Capture the shop with an open In Stock or In Demand heading.",
    );
    assert_eq!(
        status.accesskit_node().live(),
        egui::accesskit::Live::Polite
    );
    assert!(harness.query_by_label(super::PIN).is_none());
    assert!(harness.query_by_label(SECOND_PRICE).is_none());
    assert!(harness.query_by_label("The first cards have no visible heading. Compare an adjoining image to check their section.").is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn the_side_alone_cannot_replace_the_missing_track() -> Result<(), String> {
    let mut harness = super::pair(egui::vec2(1600., 2400.))?;
    read_page(
        &mut harness,
        0..0,
        &mut SectionContinuation("OUT OF STOCK x"),
    )?;
    harness.get_by_label(
        "The first cards are hidden. Include the section heading and scrollbar in your capture.",
    );
    assert!(harness.query_by_label(SECOND_PRICE).is_none());
    Ok(())
}

fn keep_first_page(harness: &mut Harness<'_, Fixture>) -> Result<TextureId, String> {
    read_page(harness, 0..HALF, &mut recovery::CorrectedShop("¤9,200/SCU"))?;
    harness.get_by_label("Price (aUEC/SCU) · 9,200").focus();
    harness.run();
    let first = recovery::detail_texture(harness)?;
    recovery::activate(harness, super::PIN);
    recovery::activate(harness, "Next image");
    Ok(first)
}

#[test]
fn touching_pages_compare_the_leading_card_until_the_kept_shop_is_cleared() -> Result<(), String> {
    let mut harness = super::pair(egui::vec2(1600., 2400.))?;
    let first = keep_first_page(&mut harness)?;
    read_page(
        &mut harness,
        HALF..2 * HALF,
        &mut SectionContinuation("OUT OF STOCK x"),
    )?;
    harness.get_by_label(
        "The open section continues in image 2. Check the first cards against the earlier heading.",
    );
    harness.get_by_label(SECOND_PRICE).focus();
    harness.run();
    harness.get_by_label("The readings differ. Neither value is confirmed.");
    let second = recovery::detail_texture(&harness)?;
    assert_ne!(first, second);
    recovery::activate(&mut harness, super::OLD);
    assert_eq!(first, recovery::detail_texture(&harness)?);
    recovery::activate(&mut harness, super::CURRENT);
    assert_eq!(second, recovery::detail_texture(&harness)?);
    recovery::activate(&mut harness, super::CLEAR);
    for label in [SECOND_PRICE, super::OLD, super::CURRENT, "Field detail"] {
        assert!(harness.query_by_label(label).is_none(), "{label}");
    }
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn one_uncovered_track_row_prevents_section_inheritance() -> Result<(), String> {
    let mut harness = super::pair(egui::vec2(1600., 2400.))?;
    keep_first_page(&mut harness)?;
    read_page(
        &mut harness,
        HALF + 1..2 * HALF,
        &mut SectionContinuation("OUT OF STOCK x"),
    )?;
    harness.get_by_label("There is a gap between images 1 and 2.");
    harness.get_by_label(super::CLEAR);
    assert!(harness.query_by_label(SECOND_PRICE).is_none());
    assert!(harness.query_by_label(super::CURRENT).is_none());
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let queue = include_str!("../../../../languages/de-DE/queue.ftl");
    let label = crate::translation::german(
        queue,
        "queue-shop_between",
        &[("first", "1"), ("second", "2")],
    )
    .unwrap();
    harness.get_by_label(&label);
    Ok(())
}

#[test]
fn gap_hints_keep_queue_numbers_when_the_upper_image_was_added_last() -> Result<(), String> {
    let mut harness = super::pair(egui::vec2(1600., 2400.))?;
    read_page(
        &mut harness,
        HALF + 1..2 * HALF - 10,
        &mut SectionContinuation("OUT OF STOCK x"),
    )?;
    harness.get_by_label("The first cards have no visible heading. Compare an adjoining image to check their section.");
    recovery::activate(&mut harness, super::PIN);
    recovery::activate(&mut harness, "Next image");
    read_page(
        &mut harness,
        10..HALF,
        &mut recovery::CorrectedShop("¤9,200/SCU"),
    )?;
    for label in [
        "Part of the list is missing above image 2.",
        "There is a gap between images 2 and 1.",
        "Part of the list is missing below image 1.",
    ] {
        harness.get_by_label(label);
    }
    assert!(harness.query_by_label(super::CURRENT).is_none());
    Ok(())
}
