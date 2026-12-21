// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Uncertified shop readings of numbered commodities.

use super::{fixture, queue, select};
use crate::pyro_gateway::{field, public_shop};
use crate::support;
use std::error::Error;
use std::sync::Arc;
use tallyline_recognition::api::ShopDetector;
use tallyline_recognition::api::model::{LayoutRefusal, NameDecision, ShopLines};
use tallyline_reference_data::api::model::{
    CachedReference, Commodity, CommodityAverages, EndpointData, ReferenceSnapshot, UexEnvironment,
};
use tallyline_reporting::api::model::GroupingWindow;
use tallyline_shared_kernel::api::model::{CommodityId, ImageRaster};
use tallyline_workflows::api;
use tallyline_workflows::api::model::{SelectedShop, ShopChoice, ShopPreview};

fn catalogue() -> Result<ReferenceSnapshot, Box<dyn Error>> {
    snapshot_with_goods([
        (128, "Ship Ammunition"),
        (201, "Ship Ammunition - Size 1"),
        (202, "Ship Ammunition - Size 2"),
        (203, "Ship Ammunition - Size 3"),
        (204, "Ship Ammunition - Size 4"),
        (205, "Ship Ammunition - Size 5"),
        (206, "Ship Ammunition - Size 6"),
        (207, "Ship Ammunition - Size 7"),
    ])
}

fn snapshot_with_goods<const N: usize>(
    entries: [(u32, &str); N],
) -> Result<ReferenceSnapshot, Box<dyn Error>> {
    let goods = entries.map(|(id, name)| {
        Commodity::new(
            CommodityId(id),
            name,
            &format!("AMMO{id}"),
            true,
            CommodityAverages::default(),
        )
    });
    let mut records = support::records()?;
    records.retain(|entry| matches!(entry.data(), EndpointData::Terminals(_)));
    records.push(CachedReference::new(
        fixture::NOW,
        EndpointData::Commodities(Vec::from(goods)),
    ));
    support::snapshot_records(records, UexEnvironment::Live)
}

struct Ammunition<'a>(&'a str);

impl ShopDetector for Ammunition<'_> {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        field(lines, "IN STOCK", 18., 101.)?;
        if let Some((head, tail)) = self.0.split_once('\n') {
            field(lines, tail, 96., 311.)?;
            field(lines, head, 96., 286.)?;
            field(lines, "800 SCU", 330., 286.)?;
            field(lines, "¤8,671/SCU", 330., 316.)
        } else {
            field(lines, self.0, 96., 286.)?;
            field(lines, "12,000 SCU", 330., 286.)?;
            field(lines, "¤6,868/SCU", 330., 316.)
        }
    }
}

#[test]
fn neither_flat_nor_wrapped_text_can_certify_any_of_the_seven_sizes() {
    let panels = public_shop().expect("masked shop");
    let snapshot = catalogue().expect("mapped catalogue");
    let sizes = NameDecision::Ambiguous((201..=207).map(CommodityId).collect());
    for size in 1..=7 {
        for separator in [" ", "\n"] {
            let name = format!("SHIP AMMUNITION -{separator}SIZE {size}");
            let rows =
                api::preview_shop(&panels, &snapshot, &mut Ammunition(&name)).expect("preview");
            let [row] = rows.as_slice() else {
                panic!("expected one complete card");
            };
            assert_eq!(row.commodity.value, sizes, "{name}");
        }
    }
}

#[test]
fn a_missing_size_line_cannot_select_the_separate_unsized_commodity() {
    let panels = public_shop().expect("masked shop");
    let snapshot = catalogue().expect("mapped catalogue");
    let mut family = vec![CommodityId(128)];
    family.extend((201..=207).map(CommodityId));
    let expected = NameDecision::Ambiguous(family);
    for text in ["SHIP AMMUNITION", "SHIP AMMUNITION -"] {
        let rows = api::preview_shop(&panels, &snapshot, &mut Ammunition(text)).expect("preview");
        let [row] = rows.as_slice() else {
            panic!("expected one complete card");
        };
        assert_eq!(row.commodity.value, expected, "{text}");
    }
}

#[test]
fn the_unsized_name_still_needs_review_when_the_catalogue_lacks_every_size() {
    let panels = public_shop().expect("masked shop");
    let snapshot = snapshot_with_goods([(128, "Ship Ammunition")]).expect("sparse catalogue");
    for text in ["SHIP AMMUNITION", "SHIP AMMUNITION -", "SHlP AMMUNITION"] {
        let rows = api::preview_shop(&panels, &snapshot, &mut Ammunition(text)).expect("preview");
        let [row] = rows.as_slice() else {
            panic!("expected one complete card");
        };
        assert_eq!(
            row.commodity.value,
            NameDecision::Ambiguous(vec![CommodityId(128)]),
            "{text}"
        );
    }
}

fn captured(seed: u8, name: &str, snapshot: &ReferenceSnapshot) -> Option<Arc<ShopPreview>> {
    ShopPreview::read_capture(
        fixture::capture(seed),
        Arc::new(public_shop()?),
        snapshot,
        &mut Ammunition(name),
    )
    .map(Arc::new)
}

fn check_wrapped_name(wrapped: &ShopPreview) -> Result<(), String> {
    let [row] = wrapped.local_rows() else {
        return Err("expected one wrapped card".into());
    };
    let [head, tail] = row.commodity.regions.as_slice() else {
        return Err("expected two parts of the same name".into());
    };
    assert_eq!([head.bounds()[1], tail.bounds()[1]], [286, 311]);
    assert_eq!(row.commodity.value.unique(), None);
    Ok(())
}

#[test]
fn each_size_needs_a_choice_before_the_draft_can_use_its_values() -> Result<(), String> {
    let snapshot = Arc::new(catalogue().expect("mapped catalogue"));
    let mut queue = queue().expect("capture queue");
    let wrapped = captured(1, "SHIP AMMUNITION -\nSIZE 7", &snapshot).ok_or("wrapped")?;
    let flat = captured(2, "SHIP AMMUNITION - SIZE 1", &snapshot).ok_or("flat")?;
    check_wrapped_name(&wrapped)?;
    let first = select(&mut queue, 1, &snapshot, Arc::clone(&wrapped))?;
    let second = select(&mut queue, 2, &snapshot, Arc::clone(&flat))?;
    let sheet = |a: &SelectedShop, b: &SelectedShop| {
        SelectedShop::worksheet(&[a, b], GroupingWindow::default(), fixture::NOW)
    };
    assert!(sheet(&first, &second).is_none());
    let size = |id| Arc::from([ShopChoice::Selected(CommodityId(id))]);
    assert!(first.clone().with_choices(&wrapped, size(128)).is_none());
    let first = first
        .with_choices(&wrapped, size(207))
        .ok_or("size seven")?;
    assert!(sheet(&first, &second).is_none());
    let second = second.with_choices(&flat, size(201)).ok_or("size one")?;
    let draft = sheet(&first, &second)
        .and_then(|sheet| sheet.draft_evidence())
        .ok_or("resolved draft evidence")?;
    assert_eq!(draft.pages().len(), 2);
    for (seed, id, stock, price) in [(1, 207, "800", "8671"), (2, 201, "12000", "6868")] {
        let page = draft
            .pages()
            .iter()
            .find(|page| page.source().capture() == fixture::capture(seed))
            .ok_or("source capture")?;
        let (_, original, choice) = page.cards().next().ok_or("original card")?;
        assert_eq!(choice, ShopChoice::Selected(CommodityId(id)));
        assert_eq!(original.commodity.value.unique(), None);
        assert_eq!(original.quantity.value, Ok(stock.parse().expect("stock")));
        assert_eq!(original.price.value, Ok(price.parse().expect("price")));
    }
    Ok(())
}
