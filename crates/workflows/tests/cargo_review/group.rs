// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole-group evidence for the selected Draft.

use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api::model::{
    CatalogueComparison, FieldMatch, LocationEvidence, NameDecision, NameEvidence, ScrollCoverage,
    ScrollGap, ScrollPage, ScrollThumb, UnlistedCommodity,
};
use tallyline_workflows::api;

use crate::fixture::{self, ALUMINUM, ARGON, HEPHAESTANITE, IRON, NOW, capture};

#[test]
fn disjoint_pages_keep_order_and_partial_names_without_a_price_catalogue() {
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1, 2]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let pages = [
        fixture::observed(1, 50, 100, "OUT OF STOCK x", "Iron").unwrap(),
        fixture::observed(2, 0, 50, "IN STOCK x", "Gold").unwrap(),
    ];
    let review = api::review_cargo(&context, &pages).unwrap();
    let evidence = review.group(&context).unwrap();
    assert_eq!(evidence.pages(), &[capture(2), capture(1)]);
    assert_eq!(evidence.scroll(), &ScrollCoverage::Complete);
    assert!(evidence.full_coverage());
    assert_eq!(evidence.partial_only(), &[ARGON]);
    assert_eq!(evidence.catalogue(), &CatalogueComparison::NoReference);
}

#[test]
fn a_track_gap_preserves_draft_rows_and_does_not_hide_unlisted_goods() {
    let mut report = fixture::draft().unwrap();
    let previous = report.clone();
    report.add_commodity(HEPHAESTANITE).unwrap();
    let original = report.clone();
    let group = fixture::group(&[1, 2]).unwrap();
    let snapshot = fixture::prices().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let pages = [
        fixture::observed(1, 50, 100, "OUT OF STOCK x", "Iron").unwrap(),
        fixture::observed(2, 0, 49, "IN STOCK x", "Gold").unwrap(),
    ];
    let review = api::review_cargo(&context, &pages).unwrap();
    let evidence = review.group(&context).unwrap();
    assert_eq!(
        evidence.scroll(),
        &ScrollCoverage::Gaps(vec![ScrollGap::Between(capture(2), capture(1))])
    );
    assert!(!evidence.full_coverage());
    assert_eq!(evidence.partial_only(), &[ARGON]);
    assert_eq!(
        evidence.catalogue(),
        &CatalogueComparison::Compared {
            unobserved: vec![HEPHAESTANITE, ALUMINUM],
            unlisted: vec![UnlistedCommodity::InconsistentSide(IRON)],
        }
    );
    assert_eq!(report, original);
    let stale = fixture::context(&previous, &group, &snapshot).unwrap();
    assert!(review.group(&stale).is_none());
}

#[test]
fn clipped_and_unresolved_names_have_different_effects_on_catalogue_hints() {
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1, 2]).unwrap();
    let snapshot = fixture::prices().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    for clipped in [true, false] {
        let mut edge = fixture::card(160.);
        if clipped {
            edge.name = None;
        }
        let last = fixture::page(
            ScrollPage::new(
                capture(1),
                CaptureInstant::Certain(NOW),
                ScrollThumb::new(50, 100, 100),
            ),
            vec![
                (fixture::card(30.), NameEvidence::Complete("Iron")),
                (edge, NameEvidence::Complete("Zzzzzz")),
            ],
            &[],
            LocationEvidence::Complete("Depot"),
            fixture::pixel,
            "OUT OF STOCK x",
        )
        .unwrap();
        let pages = [
            last,
            fixture::observed(2, 0, 50, "IN STOCK x", "Gold").unwrap(),
        ];
        let review = api::review_cargo(&context, &pages).unwrap();
        let evidence = review.group(&context).unwrap();
        assert_eq!(evidence.has_clipped_name(), clipped);
        assert_eq!(evidence.has_unbounded_name(), !clipped);
        assert!(evidence.full_coverage());
        assert!(evidence.partial_only().is_empty());
        let CatalogueComparison::Compared { unobserved, .. } = evidence.catalogue() else {
            panic!("expected a current Buy catalogue");
        };
        if clipped {
            assert_eq!(unobserved, &[HEPHAESTANITE, ALUMINUM, ARGON]);
        } else {
            assert!(unobserved.is_empty());
        }
    }
}

#[test]
fn repeated_cards_withhold_only_their_own_sizes_and_preserve_group_hints() {
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1, 2]).unwrap();
    let snapshot = fixture::prices().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let repeated = fixture::read(
        1,
        vec![
            (fixture::card(30.), NameEvidence::Complete("Gold")),
            (fixture::card(95.), NameEvidence::Complete("Gold")),
            (fixture::card(160.), NameEvidence::Complete("Argon")),
        ],
        &[("8", 124., 76.), ("16", 136., 76.), ("32", 136., 141.)],
    )
    .unwrap();
    let other = fixture::read(
        2,
        vec![(fixture::card(30.), NameEvidence::Complete("Iron"))],
        &[("8", 124., 76.), ("16", 136., 76.)],
    )
    .unwrap();
    let review = api::review_cargo(&context, &[other, repeated]).unwrap();
    assert!(review.row(&context, report.rows()[0].id()).is_none());
    assert!(review.row(&context, report.rows()[1].id()).is_some());
    let evidence = review.group(&context).unwrap();
    assert_eq!(evidence.repeated_cards(), &[report.rows()[0].commodity()]);
    let gold = evidence
        .observations()
        .iter()
        .find(|row| row.name() == &NameDecision::Unique(report.rows()[0].commodity()))
        .expect("repeated gold is still inspectable");
    let [first, second] = gold.cards() else {
        panic!("both sightings on the same page must survive");
    };
    assert_eq!(first.source().capture(), second.source().capture());
    assert_eq!((first.position(), second.position()), (1, 2));
    assert_eq!(evidence.scroll(), &ScrollCoverage::Unknown);
    assert_eq!(evidence.partial_only(), &[ARGON]);
}

#[test]
fn an_uncertain_spelling_requires_review_without_hiding_unrelated_catalogue_hints() {
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::prices().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let page = fixture::read(
        1,
        vec![(fixture::card(160.), NameEvidence::Uncertain("Argon"))],
        &[],
    )
    .unwrap();
    let review = api::review_cargo(&context, &[page]).unwrap();
    let evidence = review.group(&context).unwrap();
    assert!(evidence.has_ambiguous_name());
    assert!(!evidence.has_unbounded_name());
    let CatalogueComparison::Compared { unobserved, .. } = evidence.catalogue() else {
        panic!("expected a current Buy catalogue");
    };
    assert!(unobserved.contains(&ALUMINUM));
    assert!(!unobserved.contains(&ARGON));
}

#[test]
fn unresolved_names_keep_separate_prices_without_selecting_a_draft_row() {
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::prices().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let page = fixture::read(
        1,
        vec![
            (fixture::card(30.), NameEvidence::Uncertain("Gold")),
            (fixture::card(95.), NameEvidence::Complete("Zzzzzz")),
        ],
        &[("¤524/SCU", 121., 53.), ("¤250/SCU", 121., 118.)],
    )
    .unwrap();
    let review = api::review_cargo(&context, &[page]).unwrap();
    let evidence = review.group(&context).unwrap();
    let [possible, unknown] = evidence.observations() else {
        panic!("one observation per unresolved source");
    };
    assert!(matches!(possible.name(), NameDecision::Ambiguous(_)));
    assert_eq!(unknown.name(), &NameDecision::Unmatched);
    for (row, position, top) in [(possible, 1, 53.), (unknown, 2, 118.)] {
        let [card] = row.cards() else {
            panic!("one source")
        };
        assert_eq!(card.position(), position);
        let FieldMatch::Single(candidate) = &card.numbers().price else {
            panic!("the original price is still visible");
        };
        assert_eq!(candidate.corners[0], [121., top]);
    }
    assert!(review.row(&context, report.rows()[0].id()).is_none());
}
