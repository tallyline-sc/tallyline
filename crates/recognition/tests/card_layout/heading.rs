// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole and split section labels in the shop gutter.

use super::shop::{BoxLines, Detector};
use tallyline_recognition::api;
use tallyline_recognition::api::model::{ListViewport, Section, SideDecision};
use tallyline_shared_kernel::api::model::TradeSide;

#[test]
fn compact_headings_keep_their_side_and_section_boundaries() {
    let panels = super::panels().expect("masked shop");
    let viewport = ListViewport::new(30., 190., 50).expect("list geometry");
    let layout =
        api::assess_layout(&panels, viewport, &[super::card(90., 129.)]).expect("complete card");
    for (label, section, supported) in [
        ("  InStock ×", Section::InStock, true),
        ("INDEMAND", Section::InDemand, true),
        ("IN STOCK -", Section::InStock, true),
        ("IN DEMAND −", Section::InDemand, true),
        ("OUT OF STOCK +", Section::OutOfStock, false),
        ("SELLABLECARGO", Section::SellableCargo, false),
        ("NODEMAND", Section::NoDemand, false),
    ] {
        let shop = layout
            .read_shop(&panels, &mut Detector(&[(label, 42.)]))
            .expect("bounded line");
        assert_eq!(
            shop.section_for(0).map(|h| h.section),
            Some(section),
            "{label}"
        );
        assert_eq!(
            shop.supported_indices().next().is_some(),
            supported,
            "{label}"
        );
    }
    for label in ["I NSTOCK", "IN\tSTOCK", "INDEMAND!", "IN STOCK SALE"] {
        let shop = layout
            .read_shop(
                &panels,
                &mut Detector(&[(label, 42.), ("OUTOFSTOCK", 104.)]),
            )
            .expect("unrelated line and in-card status");
        assert!(shop.headers().is_empty(), "{label}");
        assert_eq!(shop.side(), SideDecision::Ambiguous);
    }
}

#[test]
fn split_headings_require_one_nearby_word_and_an_independent_toggle() {
    let panels = super::panels().expect("masked shop");
    let viewport = ListViewport::new(30., 190., 50).expect("list geometry");
    let layout =
        api::assess_layout(&panels, viewport, &[super::card(90., 129.)]).expect("complete card");
    let prefix = ("IN", 3., 12., 42.);
    let marker = ("×", 145., 152., 43.);
    let tail = ("STOCK", 10., 32., 43.);
    for (word, section, side) in [
        (tail, Section::InStock, TradeSide::Buy),
        (
            ("Demand", 14., 39., 41.),
            Section::InDemand,
            TradeSide::Sell,
        ),
    ] {
        let mut lines = [
            word,
            if section == Section::InDemand {
                ("−", 145., 152., 43.)
            } else {
                marker
            },
            prefix,
        ];
        for _ in 0..2 {
            let shop = layout
                .read_shop(&panels, &mut BoxLines(&lines))
                .expect("shop");
            assert_eq!(shop.side(), SideDecision::Resolved(side));
            assert_eq!(shop.supported_indices().next(), Some(0));
            assert_eq!(shop.section_for(0).map(|h| h.section), Some(section));
            lines.reverse();
        }
    }
    let previous = ("IN STOCK x", 5., 62., 32.);
    let closed = ("+", 145., 152., 43.);
    for lines in [
        &[previous, prefix, tail][..],
        &[previous, prefix, tail, closed],
        &[previous, prefix, ("STOCK +", 10., 32., 43.)],
        &[previous, prefix, ("STOCK +", 10., 32., 43.), marker],
        &[previous, ("IN x", 3., 12., 42.), tail, marker],
        &[previous, prefix, tail, ("×", 145., 152., 47.)],
        &[previous, prefix, tail, marker, closed],
        &[previous, prefix, tail, tail, marker],
        &[previous, prefix, prefix, tail, marker],
        &[previous, prefix, ("EXTRA", 35., 46., 42.), tail, marker],
        &[previous, prefix, tail, ("×", 145., 152., 55.)],
        &[previous, prefix, tail, ("×", 145., 152., 37.)],
        &[previous, prefix, tail, ("×", 75., 82., 43.)],
        &[
            previous,
            prefix,
            ("SHOP QUANTITY", 36., 93., 42.),
            tail,
            marker,
        ],
    ] {
        let shop = layout
            .read_shop(&panels, &mut BoxLines(lines))
            .expect("shop");
        assert_eq!(shop.supported_indices().count(), 0, "{lines:?}");
    }
    for word in [
        ("STOCK", 10., 32., 46.),
        ("STOCK", 16., 40., 42.),
        ("STOCK", 10., 32., 92.),
        ("ST0CK", 10., 32., 42.),
    ] {
        let shop = layout
            .read_shop(&panels, &mut BoxLines(&[prefix, word, marker]))
            .expect("unrelated fragment");
        assert_eq!(shop.side(), SideDecision::Ambiguous);
        assert!(shop.section_for(0).is_none());
    }
}

#[test]
fn one_tall_toggle_cannot_open_two_split_headings_in_either_order() {
    let panels = super::panels().expect("masked shop");
    let viewport = ListViewport::new(30., 190., 50).expect("list geometry");
    let layout =
        api::assess_layout(&panels, viewport, &[super::card(90., 129.)]).expect("complete card");
    let mut parts = [
        ("IN", 3., 12., 42.),
        ("STOCK", 10., 32., 42.),
        ("IN", 3., 12., 50.),
        ("DEMAND", 10., 32., 50.),
        ("x", 145., 152., 46.),
    ];
    for _ in 0..2 {
        let shop = layout
            .read_shop(&panels, &mut BoxLines(&parts))
            .expect("shop");
        assert_eq!(shop.side(), SideDecision::Ambiguous);
        assert!(shop.headers().is_empty());
        assert_eq!(shop.supported_indices().count(), 0);
        parts.reverse();
    }
}

#[test]
fn a_shared_toggle_cannot_release_an_adjacent_whole_heading() {
    let panels = super::panels().expect("masked shop");
    let viewport = ListViewport::new(30., 190., 50).expect("list geometry");
    let layout =
        api::assess_layout(&panels, viewport, &[super::card(90., 129.)]).expect("complete card");
    let mut parts = [
        ("IN", 3., 12., 42.),
        ("STOCK", 10., 32., 42.),
        ("INDEMAND", 3., 40., 50.),
        ("+", 145., 152., 46.),
    ];
    for _ in 0..2 {
        let shop = layout
            .read_shop(&panels, &mut BoxLines(&parts))
            .expect("shop");
        assert_eq!(shop.headers().len(), 1);
        assert_eq!(shop.headers()[0].section, Section::InDemand);
        assert_eq!(shop.supported_indices().count(), 0);
        parts.reverse();
    }
}
