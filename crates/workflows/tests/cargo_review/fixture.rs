// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Size-specific card strips and observations.

#[path = "terminal.rs"]
mod terminal;

use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api::model::{
    CardGeometry, LayoutRefusal, LocationEvidence, NameEvidence, ScrollPage,
};
use tallyline_workflows::api::model::CargoPage;
pub(super) use terminal::{
    ALUMINUM, ARGON, HEPHAESTANITE, IRON, NOW, blank, capture, card, context, draft, group,
    observed, page, pixel, prices, snapshot_with,
};

pub(super) fn snapshot() -> Result<tallyline_reference_data::api::model::ReferenceSnapshot, String>
{
    terminal::snapshot_with(None)
}

pub(super) fn broken(x: u32, y: u32) -> u32 {
    if x == 124 && y == 76 {
        0xff00_0000
    } else {
        blank(x, y)
    }
}

pub(super) fn read<'name>(
    seed: u8,
    cards: Vec<(CardGeometry<'_>, NameEvidence<'name>)>,
    text: &[(&str, f64, f64)],
) -> Result<CargoPage<'name>, LayoutRefusal> {
    shop(
        seed,
        cards,
        text,
        LocationEvidence::Complete("Depot"),
        pixel,
    )
}

pub(super) fn shop<'name>(
    seed: u8,
    cards: Vec<(CardGeometry<'_>, NameEvidence<'name>)>,
    text: &[(&str, f64, f64)],
    selector: LocationEvidence<'name>,
    draw: fn(u32, u32) -> u32,
) -> Result<CargoPage<'name>, LayoutRefusal> {
    let scroll = ScrollPage::new(capture(seed), CaptureInstant::Certain(NOW), None);
    page(scroll, cards, text, selector, draw, "IN STOCK x")
}

pub(super) fn gold_page(
    seed: u8,
    text: &[(&str, f64, f64)],
) -> Result<CargoPage<'static>, LayoutRefusal> {
    read(
        seed,
        vec![(card(30.), NameEvidence::Complete("Gold"))],
        text,
    )
}
