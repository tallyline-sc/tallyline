// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent captured-side assortment checks for supported card indices.

#[path = "consistency.rs"]
mod consistency;
#[path = "containment.rs"]
mod containment;
#[path = "freshness.rs"]
mod freshness;
#[path = "gaps.rs"]
mod gaps;

use super::{NOW, cached, kiosk, shop};
use tallyline_recognition::api::TerminalResolver;
use tallyline_recognition::api::model::{
    Assortment, LocationEvidence, NameDecision, TerminalDecision, TerminalResolutionSettings,
};
use tallyline_reference_data::api::model::{
    Commodity, CommodityAverages, EndpointData, InvalidPrior, PricePrior, PriorProvenance,
    PriorValues, ReferenceSnapshot, TerminalPriors, UexEnvironment,
};
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp, TradeSide};

const LIVE: UexEnvironment = UexEnvironment::Live;
const TERMINAL: TerminalId = TerminalId(9);

fn labels() -> EndpointData {
    EndpointData::Terminals(vec![kiosk(TERMINAL.0, "Desk")])
}

fn terminal_snapshot(rows: Vec<PricePrior>) -> Result<ReferenceSnapshot, InvalidPrior> {
    let prices = TerminalPriors::new(TERMINAL, rows)?;
    Ok(cached(
        LIVE,
        [goods(), labels(), EndpointData::TerminalPriors(prices)],
    ))
}

fn price_rows(
    side: TradeSide,
    at: Timestamp,
    goods: &[u32],
) -> Result<Vec<PricePrior>, Box<dyn std::error::Error>> {
    goods
        .iter()
        .map(|&good| -> Result<_, Box<dyn std::error::Error>> {
            Ok(PricePrior::new(
                CommodityId(good),
                side,
                PriorValues {
                    price: "1".parse()?,
                    stock: "0".parse()?,
                    status: None,
                    container_sizes: Vec::new(),
                },
                PriorProvenance {
                    game_version: "4.10".into(),
                    modified_at: at,
                },
            )?)
        })
        .collect()
}

fn prices(
    id: u32,
    side: TradeSide,
    at: Timestamp,
    goods: &[u32],
) -> Result<EndpointData, Box<dyn std::error::Error>> {
    let rows = price_rows(side, at, goods)?;
    Ok(EndpointData::TerminalPriors(TerminalPriors::new(
        TerminalId(id),
        rows,
    )?))
}

fn goods() -> EndpointData {
    EndpointData::Commodities(
        (1..=8)
            .map(|id| {
                Commodity::new(
                    CommodityId(id),
                    &format!("Material {id}"),
                    "MAT",
                    true,
                    CommodityAverages::new(None, None),
                )
            })
            .collect(),
    )
}

fn unique(id: u32) -> NameDecision {
    NameDecision::Unique(CommodityId(id))
}

#[test]
fn r_ocr_8__a_single_terminal_with_two_missing_goods_requires_selection() {
    let snapshot = cached(
        UexEnvironment::Live,
        [
            goods(),
            EndpointData::Terminals(vec![kiosk(9, "TDD")]),
            prices(9, TradeSide::Buy, NOW, &[1, 2, 3]).unwrap(),
        ],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let read = |middle, last| {
        resolver.resolve(
            LocationEvidence::Complete("TDD"),
            &shop,
            &[unique(1), middle, last],
        )
    };
    let mismatch = read(unique(7), unique(8));
    assert!(matches!(mismatch, TerminalDecision::Ambiguous(items)
        if items.len() == 1 && items[0].terminal() == TerminalId(9)
            && items[0].assessment() == &Assortment::LocationAssortmentMismatch(vec![CommodityId(7), CommodityId(8)])
    ));
    assert_eq!(
        read(unique(3), unique(2)),
        TerminalDecision::Resolved(TerminalId(9))
    );
    assert_eq!(
        read(unique(3), unique(3)),
        TerminalDecision::NoReference(TerminalId(9))
    );
    assert_eq!(
        read(NameDecision::Ambiguous(vec![CommodityId(2)]), unique(3)),
        TerminalDecision::NoReference(TerminalId(9))
    );
}

#[test]
fn r_ocr_8__a_missing_competitor_side_or_stale_reference_cannot_be_scored_as_zero() {
    let labels = EndpointData::Terminals(vec![kiosk(9, "Gateway"), kiosk(12, "Gateway")]);
    let matching = prices(9, TradeSide::Buy, NOW, &[1, 2, 3, 5, 6, 8]).unwrap();
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let decide = |competitor| {
        let snapshot = cached(
            UexEnvironment::Live,
            [goods(), labels.clone(), matching.clone(), competitor],
        );
        TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default()).resolve(
            LocationEvidence::Complete("Gateway"),
            &shop,
            &[unique(1), unique(2), unique(3)],
        )
    };
    assert_eq!(
        decide(prices(12, TradeSide::Buy, NOW, &[1, 2]).unwrap()),
        TerminalDecision::Resolved(TerminalId(9))
    );
    for competitor in [
        prices(12, TradeSide::Buy, NOW, &[1, 2, 3]).unwrap(),
        prices(12, TradeSide::Sell, NOW, &[1, 2]).unwrap(),
        prices(12, TradeSide::Buy, NOW, &[]).unwrap(),
        prices(12, TradeSide::Buy, Timestamp::from_seconds(1), &[1, 2]).unwrap(),
    ] {
        assert!(
            matches!(decide(competitor), TerminalDecision::Ambiguous(items) if items.len() == 2)
        );
    }
}

#[test]
fn r_ocr_8__a_good_assortment_cannot_repair_a_damaged_location_number() {
    let snapshot = cached(
        UexEnvironment::Live,
        [
            goods(),
            EndpointData::Terminals(vec![kiosk(9, "MIC-L1"), kiosk(12, "MIC-L15")]),
            prices(9, TradeSide::Buy, NOW, &[1, 2, 3]).unwrap(),
            prices(12, TradeSide::Buy, NOW, &[2]).unwrap(),
        ],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let read = |text| {
        resolver.resolve(
            LocationEvidence::Complete(text),
            &shop,
            &[unique(1), unique(2), unique(3)],
        )
    };
    assert!(matches!(read("MIC-L?"), TerminalDecision::Ambiguous(items) if items.len() == 2));
    assert_eq!(read("MIC-L1"), TerminalDecision::Resolved(TerminalId(9)));
    assert!(
        matches!(read("MIC-L15"), TerminalDecision::Ambiguous(items) if items.len() == 1 && items[0].terminal() == TerminalId(12))
    );
    assert_eq!(read("Area18"), TerminalDecision::Resolved(TerminalId(9)));
    assert!(matches!(
        resolver.resolve(LocationEvidence::Uncertain("Area18"), &shop, &[unique(1), unique(2), unique(3)]),
        TerminalDecision::Ambiguous(items) if items.len() == 2
    ));
}

#[test]
fn r_ocr_8__settings_only_raise_the_minimum_and_the_containment_margin() {
    for values in [(2, 25), (129, 25), (3, 24), (3, 101)] {
        assert!(TerminalResolutionSettings::new(values.0, values.1).is_err());
    }
    let snapshot = cached(
        UexEnvironment::Live,
        [
            goods(),
            EndpointData::Terminals(vec![kiosk(9, "TDD"), kiosk(10, "TDD")]),
            prices(9, TradeSide::Buy, NOW, &[1, 2, 3]).unwrap(),
            prices(10, TradeSide::Buy, NOW, &[1, 3]).unwrap(),
        ],
    );
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let at = |minimum, margin| {
        let settings = TerminalResolutionSettings::new(minimum, margin).unwrap();
        TerminalResolver::new(&snapshot, NOW, settings).resolve(
            LocationEvidence::Complete("TDD"),
            &shop,
            &[unique(1), unique(2), unique(3)],
        )
    };
    assert_eq!(at(3, 33), TerminalDecision::Resolved(TerminalId(9)));
    assert!(matches!(at(3, 34), TerminalDecision::Ambiguous(_)));
    assert!(matches!(at(4, 25), TerminalDecision::Ambiguous(_)));
}

#[test]
fn r_ocr_8__a_wrong_card_count_or_an_unknown_identity_cannot_supply_a_vote() {
    let snapshot = cached(
        UexEnvironment::Live,
        [
            goods(),
            EndpointData::Terminals(vec![kiosk(9, "TDD")]),
            prices(9, TradeSide::Buy, NOW, &[1, 2, 3, 9]).unwrap(),
        ],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let read =
        |names: &[NameDecision]| resolver.resolve(LocationEvidence::Complete("TDD"), &shop, names);
    let abstain = TerminalDecision::NoReference(TerminalId(9));
    assert_eq!(read(&[unique(1), unique(2), unique(9)]), abstain);
    assert_eq!(read(&[unique(1), unique(2), unique(3), unique(1)]), abstain);
    assert_eq!(read(&[unique(1), unique(2)]), abstain);
}

#[test]
fn r_ocr_8__supported_sell_cards_count_only_for_a_consistent_sell_capture() {
    let snapshot = cached(
        UexEnvironment::Live,
        [
            goods(),
            EndpointData::Terminals(vec![kiosk(9, "TDD")]),
            prices(9, TradeSide::Sell, NOW, &[1, 2, 3]).unwrap(),
        ],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let read = |lines: &[(&str, f64)]| {
        resolver.resolve(
            LocationEvidence::Complete("TDD"),
            &shop(lines).unwrap(),
            &[unique(1), unique(2), unique(3)],
        )
    };
    assert_eq!(
        read(&[("IN DEMAND", 34.)]),
        TerminalDecision::Resolved(TerminalId(9))
    );
    for lines in [
        &[("IN STOCK", 34.)][..],
        &[("IN DEMAND", 34.), ("NO DEMAND", 78.)],
        &[("IN STOCK", 34.), ("IN DEMAND", 78.)],
        &[("SELLABLE CARGO", 34.)],
    ] {
        assert_eq!(
            read(lines),
            TerminalDecision::NoReference(TerminalId(9)),
            "{lines:?}"
        );
    }
}
