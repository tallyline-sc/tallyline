// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Catalogue hints for groups with a chosen terminal.

use super::{NOW, cached, goods, kiosk, price_rows, prices, shop, unique};
use crate::shop::Detector;
use crate::{card, panels};
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api::model::{
    CatalogueComparison, ListViewport, NameDecision, Scan, ScrollPage, ScrollThumb, ShopReading,
    StitchedScan, TerminalResolutionSettings,
};
use tallyline_recognition::api::{self, StitchingService, TerminalResolver};
use tallyline_reference_data::api::model::{EndpointData, TerminalPriors, UexEnvironment};
use tallyline_shared_kernel::api::model::{
    CaptureId, CommodityId, TerminalId, Timestamp, TradeSide,
};

const LIVE: UexEnvironment = UexEnvironment::Live;
const TERMINAL: TerminalId = TerminalId(9);

fn labels() -> EndpointData {
    EndpointData::Terminals(vec![kiosk(TERMINAL.0, "Desk")])
}

fn page(id: u8, start: u32, end: u32) -> ScrollPage {
    ScrollPage::new(
        CaptureId::from_sha256([id; 32]),
        CaptureInstant::Certain(NOW),
        ScrollThumb::new(start, end, 100),
    )
}

fn single_page<'a>(
    shop: &'a ShopReading,
    names: &'a [NameDecision],
    side: TradeSide,
) -> Result<StitchedScan<'a>, String> {
    let scan = Scan::new(page(1, 0, 100), shop, names).map_err(|error| format!("{error:?}"))?;
    StitchingService::new(side)
        .stitch(&[scan])
        .map_err(|error| format!("{error:?}"))
}

#[test]
fn r_ocr_11_q_catalogue__listing_gaps_leave_full_geometry_and_original_readings_intact() {
    let listing = prices(TERMINAL.0, TradeSide::Buy, NOW, &[5, 3, 1]).unwrap();
    let snapshot = cached(LIVE, [goods(), labels(), listing]);
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN STOCK x", 34.), ("OUT OF STOCK x", 120.)]).unwrap();
    let names = [unique(8), unique(3), unique(6)];
    let group = single_page(&shop, &names, TradeSide::Buy).unwrap();
    assert_eq!(
        resolver.compare_catalogue(LIVE, TERMINAL, &group),
        CatalogueComparison::Compared {
            unobserved: vec![CommodityId(1), CommodityId(5)],
            unlisted: vec![CommodityId(6), CommodityId(8)],
        }
    );
    assert!(group.coverage().full_coverage());
    assert!(group.rows().iter().map(|row| row.name()).eq(&names));
}

#[test]
fn r_ocr_11_q_catalogue__the_entire_captured_side_and_fetch_must_still_be_current() {
    let shop = shop(&[("IN DEMAND x", 34.)]).unwrap();
    let names = [unique(1), unique(2), unique(3)];
    let group = single_page(&shop, &names, TradeSide::Sell).unwrap();
    let compare = |now, modified, settings| {
        let mut rows = price_rows(TradeSide::Sell, NOW, &[1, 2, 3]).unwrap();
        rows.extend(price_rows(TradeSide::Sell, modified, &[4]).unwrap());
        rows.extend(price_rows(TradeSide::Buy, Timestamp::from_seconds(1), &[5]).unwrap());
        let priors = TerminalPriors::new(TERMINAL, rows).unwrap();
        let snapshot = cached(
            LIVE,
            [goods(), labels(), EndpointData::TerminalPriors(priors)],
        );
        TerminalResolver::new(&snapshot, now, settings).compare_catalogue(LIVE, TERMINAL, &group)
    };
    let defaults = TerminalResolutionSettings::default;
    let valid = CatalogueComparison::Compared {
        unobserved: vec![CommodityId(4)],
        unlisted: vec![],
    };
    let abstain = CatalogueComparison::NoReference;
    let after = |age| Timestamp::from_millis(NOW.seconds() * 1_000 + age);
    let expired = 15 * 86_400_000 + 1;
    assert_eq!(
        compare(NOW, Timestamp::from_seconds(1), defaults()),
        abstain
    );
    assert_eq!(compare(NOW, after(1), defaults()), abstain);
    assert_eq!(compare(after(expired - 1), NOW, defaults()), valid);
    assert_eq!(compare(after(expired), NOW, defaults()), abstain);
    let raised = defaults().with_staleness(std::num::NonZeroU32::new(16));
    assert_eq!(compare(after(expired), NOW, raised), valid);
}

#[test]
fn r_ocr_11_q_catalogue__absence_and_a_successfully_fetched_empty_side_are_distinct() {
    let shop = shop(&[("IN STOCK x", 34.)]).unwrap();
    let names = [unique(1), unique(2), unique(3)];
    let group = single_page(&shop, &names, TradeSide::Buy).unwrap();
    let compare = |environment, listing: Option<EndpointData>, from| {
        let snapshot = cached(environment, [goods(), labels()].into_iter().chain(listing));
        TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default())
            .compare_catalogue(from, TERMINAL, &group)
    };
    let other = prices(TERMINAL.0, TradeSide::Sell, NOW, &[1, 2, 3]).unwrap();
    let empty = prices(TERMINAL.0, TradeSide::Buy, NOW, &[]).unwrap();
    let buy = prices(TERMINAL.0, TradeSide::Buy, NOW, &[4]).unwrap();
    let unavailable = CatalogueComparison::NoReference;
    assert_eq!(compare(LIVE, None, LIVE), unavailable);
    assert_eq!(
        compare(LIVE, Some(buy.clone()), UexEnvironment::Ptu),
        unavailable
    );
    assert_eq!(
        compare(UexEnvironment::Ptu, Some(buy), UexEnvironment::Ptu),
        unavailable
    );
    for listing in [empty, other] {
        assert_eq!(
            compare(LIVE, Some(listing), LIVE),
            CatalogueComparison::EmptySide {
                unlisted: vec![CommodityId(1), CommodityId(2), CommodityId(3)],
            }
        );
    }
}

#[test]
fn r_ocr_11_q_catalogue__even_an_empty_listing_requires_a_current_fetch() {
    let shop = shop(&[("IN STOCK x", 34.)]).unwrap();
    let names = [unique(1), unique(2), unique(3)];
    let group = single_page(&shop, &names, TradeSide::Buy).unwrap();
    let empty = prices(TERMINAL.0, TradeSide::Buy, NOW, &[]).unwrap();
    let snapshot = cached(LIVE, [goods(), labels(), empty]);
    let fetched = NOW.seconds() * 1_000;
    for millis in [fetched - 1, fetched + 15 * 86_400_000 + 1] {
        let now = Timestamp::from_millis(millis);
        let resolver = TerminalResolver::new(&snapshot, now, TerminalResolutionSettings::default());
        assert_eq!(
            resolver.compare_catalogue(LIVE, TERMINAL, &group),
            CatalogueComparison::NoReference
        );
    }
}

#[test]
fn r_ocr_11_q_catalogue__a_stale_identity_cannot_supply_a_partial_comparison() {
    let shop = shop(&[("IN STOCK x", 34.)]).unwrap();
    let compare = |terminals, prices_at_terminal: &[u32], observed| {
        let listing = prices(TERMINAL.0, TradeSide::Buy, NOW, prices_at_terminal).unwrap();
        let snapshot = cached(LIVE, [goods(), terminals, listing]);
        let names = [unique(1), unique(2), unique(observed)];
        let group = single_page(&shop, &names, TradeSide::Buy).unwrap();
        TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default())
            .compare_catalogue(LIVE, TERMINAL, &group)
    };
    let other = EndpointData::Terminals(vec![kiosk(10, "Desk")]);
    let unavailable = CatalogueComparison::NoReference;
    assert_eq!(compare(other, &[1, 2, 4], 3), unavailable);
    assert_eq!(compare(labels(), &[1, 2, 4, 99], 3), unavailable);
    assert_eq!(compare(labels(), &[1, 2, 4], 99), unavailable);
}

#[test]
fn r_ocr_11_q_catalogue__the_work_limit_counts_prices_on_both_sides_before_comparing() {
    let shop = shop(&[("IN DEMAND x", 34.)]).unwrap();
    let names = [unique(1), unique(2), unique(3)];
    let group = single_page(&shop, &names, TradeSide::Sell).unwrap();
    let compare = |total| {
        let others: Vec<_> = (5..=total).collect();
        let mut rows = price_rows(TradeSide::Sell, NOW, &[1, 2, 3, 4]).unwrap();
        rows.extend(price_rows(TradeSide::Buy, NOW, &others).unwrap());
        let priors = TerminalPriors::new(TERMINAL, rows).unwrap();
        let snapshot = cached(
            LIVE,
            [goods(), labels(), EndpointData::TerminalPriors(priors)],
        );
        TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default())
            .compare_catalogue(LIVE, TERMINAL, &group)
    };
    assert_eq!(
        compare(65_536),
        CatalogueComparison::Compared {
            unobserved: vec![CommodityId(4)],
            unlisted: vec![]
        }
    );
    assert_eq!(compare(65_537), CatalogueComparison::LimitExceeded);
}

#[test]
fn r_ocr_11_q_catalogue__a_contradictory_side_cannot_report_the_whole_listing_as_absent() {
    let shop = shop(&[("IN DEMAND x", 34.)]).unwrap();
    let names = [unique(1), unique(2), unique(3)];
    let group = single_page(&shop, &names, TradeSide::Buy).unwrap();
    let listing = prices(TERMINAL.0, TradeSide::Buy, NOW, &[4, 5, 6]).unwrap();
    let snapshot = cached(LIVE, [goods(), labels(), listing]);
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    assert_eq!(
        resolver.compare_catalogue(LIVE, TERMINAL, &group),
        CatalogueComparison::SideConflict
    );
}

#[test]
fn r_ocr_11_q_catalogue__excluded_partial_and_ambiguous_names_can_only_suppress_absence() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [
        card(46., 74.),
        card(88., 116.),
        card(130., 159.),
        card(162., 205.),
    ];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let headings = [("NO DEMAND x", 34.), ("IN DEMAND x", 79.)];
    let shop = layout.read_shop(&panels, &mut Detector(&headings)).unwrap();
    let names = [
        unique(1),
        NameDecision::Ambiguous(vec![CommodityId(2), CommodityId(3)]),
        unique(4),
        unique(5),
    ];
    let group = single_page(&shop, &names, TradeSide::Sell).unwrap();
    let compare = |ids: &[u32]| {
        let listing = prices(TERMINAL.0, TradeSide::Sell, NOW, ids).unwrap();
        let snapshot = cached(LIVE, [goods(), labels(), listing]);
        TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default())
            .compare_catalogue(LIVE, TERMINAL, &group)
    };
    for ids in [&[1, 2, 3, 5, 6][..], &[6][..]] {
        assert_eq!(
            compare(ids),
            CatalogueComparison::Compared {
                unobserved: vec![CommodityId(6)],
                unlisted: vec![CommodityId(4)],
            }
        );
    }
    assert!(group.partial_only().eq([CommodityId(5)]));
    assert!(!group.coverage().full_coverage());
}

#[test]
fn r_ocr_11_q_catalogue__an_unbounded_name_keeps_unlisted_readings_but_blocks_absence() {
    let shop = shop(&[("IN STOCK x", 34.), ("OUT OF STOCK x", 120.)]).unwrap();
    let listing = prices(TERMINAL.0, TradeSide::Buy, NOW, &[1, 4]).unwrap();
    let snapshot = cached(LIVE, [goods(), labels(), listing]);
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    for name in [
        NameDecision::Unmatched,
        NameDecision::LimitExceeded,
        NameDecision::Ambiguous(vec![]),
    ] {
        let names = [unique(1), unique(2), name];
        let group = single_page(&shop, &names, TradeSide::Buy).unwrap();
        assert_eq!(
            resolver.compare_catalogue(LIVE, TERMINAL, &group),
            CatalogueComparison::Compared {
                unobserved: vec![],
                unlisted: vec![CommodityId(2)]
            }
        );
        assert!(group.coverage().full_coverage());
    }
}

#[test]
fn r_ocr_11_q_catalogue__a_second_capture_clears_only_the_goods_it_accounts_for() {
    let shop = shop(&[("IN STOCK x", 34.)]).unwrap();
    let listing = prices(TERMINAL.0, TradeSide::Buy, NOW, &[1, 4, 5, 6, 7]).unwrap();
    let snapshot = cached(LIVE, [goods(), labels(), listing]);
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let first = [unique(1), unique(2), unique(3)];
    let second = [unique(3), unique(4), unique(5)];
    let top = Scan::new(page(1, 0, 40), &shop, &first).unwrap();
    let end = Scan::new(page(2, 60, 100), &shop, &second).unwrap();
    let service = StitchingService::new(TradeSide::Buy);
    let before = service.stitch(std::slice::from_ref(&top)).unwrap();
    let after = service.stitch(&[end, top]).unwrap();
    let compare = |group| resolver.compare_catalogue(LIVE, TERMINAL, group);
    let expected = |unobserved| CatalogueComparison::Compared {
        unobserved,
        unlisted: vec![CommodityId(2), CommodityId(3)],
    };
    assert_eq!(
        compare(&before),
        expected(vec![
            CommodityId(4),
            CommodityId(5),
            CommodityId(6),
            CommodityId(7)
        ])
    );
    assert_eq!(
        compare(&after),
        expected(vec![CommodityId(6), CommodityId(7)])
    );
    assert!(!after.coverage().full_coverage());
}
