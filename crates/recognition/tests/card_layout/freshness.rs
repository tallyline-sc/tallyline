// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Prior age and cumulative work limits across a complete candidate set.

use super::{NOW, cached, goods, kiosk, price_rows, prices, shop, unique};
use tallyline_recognition::api::TerminalResolver;
use tallyline_recognition::api::model::{
    LocationEvidence, TerminalDecision, TerminalResolutionSettings,
};
use tallyline_reference_data::api::model::{EndpointData, TerminalPriors, UexEnvironment};
use tallyline_shared_kernel::api::model::{TerminalId, Timestamp, TradeSide};

#[test]
fn r_ocr_8__a_missing_test_branch_price_or_expired_assortment_never_confirms_a_location() {
    let labels = EndpointData::Terminals(vec![kiosk(9, "TDD")]);
    let matching = prices(9, TradeSide::Buy, NOW, &[1, 2, 3]).unwrap();
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let later = |age| Timestamp::from_millis(NOW.seconds() * 1_000 + age);
    let at = |now, settings, environment| {
        let snapshot = cached(environment, [goods(), labels.clone(), matching.clone()]);
        TerminalResolver::new(&snapshot, now, settings).resolve(
            LocationEvidence::Complete("TDD"),
            &shop,
            &[unique(1), unique(2), unique(3)],
        )
    };
    let confirmed = TerminalDecision::Resolved(TerminalId(9));
    let abstain = TerminalDecision::NoReference(TerminalId(9));
    let ttl = 15 * 86_400_000;
    let defaults = TerminalResolutionSettings::default;
    assert_eq!(at(later(ttl), defaults(), UexEnvironment::Live), confirmed);
    assert_eq!(
        at(later(ttl + 1), defaults(), UexEnvironment::Live),
        abstain
    );
    assert_eq!(at(NOW, defaults(), UexEnvironment::Ptu), abstain);
    assert_eq!(
        at(Timestamp::from_seconds(1), defaults(), UexEnvironment::Live),
        abstain
    );
    let raised = defaults().with_staleness(std::num::NonZeroU32::new(16));
    assert_eq!(at(later(ttl + 1), raised, UexEnvironment::Live), confirmed);
}

#[test]
fn r_ocr_8__a_single_expired_row_only_affects_its_own_side() {
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let decide = |side| {
        let mut rows = price_rows(TradeSide::Buy, NOW, &[1, 2, 3]).unwrap();
        rows.extend(price_rows(side, Timestamp::from_seconds(1), &[4]).unwrap());
        let snapshot = cached(
            UexEnvironment::Live,
            [
                goods(),
                EndpointData::Terminals(vec![kiosk(9, "TDD")]),
                EndpointData::TerminalPriors(TerminalPriors::new(TerminalId(9), rows).unwrap()),
            ],
        );
        TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default()).resolve(
            LocationEvidence::Complete("TDD"),
            &shop,
            &[unique(1), unique(2), unique(3)],
        )
    };
    assert_eq!(
        decide(TradeSide::Buy),
        TerminalDecision::NoReference(TerminalId(9))
    );
    assert_eq!(
        decide(TradeSide::Sell),
        TerminalDecision::Resolved(TerminalId(9))
    );
}

#[test]
fn r_ocr_8__the_row_budget_applies_across_terminals_and_both_sides() {
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let decide = |extra: u32| {
        let other_side: Vec<_> = (1..=65_533 + extra).collect();
        let snapshot = cached(
            UexEnvironment::Live,
            [
                goods(),
                EndpointData::Terminals(vec![kiosk(9, "Gateway"), kiosk(12, "Gateway")]),
                prices(9, TradeSide::Buy, NOW, &[1, 2, 3]).unwrap(),
                prices(12, TradeSide::Sell, NOW, &other_side).unwrap(),
            ],
        );
        TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default()).resolve(
            LocationEvidence::Complete("Gateway"),
            &shop,
            &[unique(1), unique(2), unique(3)],
        )
    };
    assert!(matches!(decide(0), TerminalDecision::Ambiguous(items) if items.len() == 2));
    assert_eq!(decide(1), TerminalDecision::LimitExceeded);
}
