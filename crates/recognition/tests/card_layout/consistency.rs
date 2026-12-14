// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Consistency of supplied cards with published terminal prices.

use super::gaps::single_page;
use super::{
    LIVE, NOW, TERMINAL, cached, goods, labels, price_rows, prices, shop, terminal_snapshot, unique,
};
use tallyline_recognition::api::TerminalResolver;
use tallyline_recognition::api::model::{
    CatalogueComparison, Confidence, TerminalResolutionSettings, UnlistedCommodity,
};
use tallyline_reference_data::api::model::{EndpointData, UexEnvironment};
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp, TradeSide};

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
    let empty_side =
        |reason: fn(CommodityId) -> UnlistedCommodity| CatalogueComparison::EmptySide {
            unlisted: [1, 2, 3].map(CommodityId).map(reason).to_vec(),
        };
    assert_eq!(
        compare(LIVE, Some(empty), LIVE),
        empty_side(UnlistedCommodity::UnexpectedCommodity)
    );
    assert_eq!(
        compare(LIVE, Some(other), LIVE),
        empty_side(UnlistedCommodity::InconsistentSide)
    );
}

#[test]
fn r_val_3_q_assortment__unlisted_rows_keep_the_reason_and_the_original_reading() {
    let mut rows = price_rows(TradeSide::Buy, NOW, &[1, 4]).unwrap();
    rows.extend(price_rows(TradeSide::Sell, NOW, &[3]).unwrap());
    let snapshot = terminal_snapshot(rows).unwrap();
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[]).unwrap();
    let names = [unique(3), unique(1), unique(2)];
    let group = single_page(&shop, &names, TradeSide::Buy).unwrap();
    assert_eq!(
        resolver.compare_catalogue(LIVE, TERMINAL, &group),
        CatalogueComparison::Compared {
            unobserved: vec![CommodityId(4)],
            unlisted: vec![
                UnlistedCommodity::UnexpectedCommodity(CommodityId(2)),
                UnlistedCommodity::InconsistentSide(CommodityId(3)),
            ],
        }
    );
    assert!(group.rows().iter().map(|row| row.name()).eq(&names));
}

#[test]
fn r_val_3_q_assortment__an_unreliable_opposite_price_cannot_prove_a_side_conflict() {
    let shop = shop(&[("IN DEMAND x", 34.)]).unwrap();
    let names = [unique(1), unique(2), unique(3)];
    let group = single_page(&shop, &names, TradeSide::Sell).unwrap();
    for modified in [
        Timestamp::from_seconds(1),
        Timestamp::from_seconds(NOW.seconds() + 1),
    ] {
        let mut rows = price_rows(TradeSide::Sell, NOW, &[3, 4]).unwrap();
        rows.extend(price_rows(TradeSide::Buy, modified, &[2]).unwrap());
        rows.extend(price_rows(TradeSide::Buy, NOW, &[1]).unwrap());
        let snapshot = terminal_snapshot(rows).unwrap();
        let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
        assert_eq!(
            resolver.compare_catalogue(LIVE, TERMINAL, &group),
            CatalogueComparison::Compared {
                unobserved: vec![CommodityId(4)],
                unlisted: vec![
                    UnlistedCommodity::InconsistentSide(CommodityId(1)),
                    UnlistedCommodity::UnverifiedSide(CommodityId(2)),
                ],
            }
        );
    }
}

#[test]
fn r_val_3_q_assortment__every_unlisted_reading_needs_confirmation_and_keeps_stricter_limits() {
    let id = CommodityId(3);
    let clean = Confidence::new(0.95).unwrap();
    let confirm = Confidence::new(0.75).unwrap();
    let correct = Confidence::new(0.30).unwrap();
    for finding in [
        UnlistedCommodity::UnexpectedCommodity(id),
        UnlistedCommodity::InconsistentSide(id),
        UnlistedCommodity::UnverifiedSide(id),
    ] {
        assert_eq!(finding.cap(clean), confirm);
        assert_eq!(finding.cap(correct), correct);
        assert_eq!(finding.commodity(), id);
    }
}
