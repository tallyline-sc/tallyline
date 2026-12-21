// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Containment depends only on distinct captured goods.

use super::{NOW, cached, goods, kiosk, prices, shop, unique};
use proptest::test_runner::TestError;
use tallyline_recognition::api::TerminalResolver;
use tallyline_recognition::api::model::{
    LocationEvidence, TerminalDecision, TerminalResolutionSettings,
};
use tallyline_reference_data::api::model::{EndpointData, UexEnvironment};
use tallyline_shared_kernel::api::model::{TerminalId, TradeSide};

#[test]
fn r_ocr_8__extra_catalogue_goods_and_terminal_order_do_not_penalise_full_coverage()
-> Result<(), TestError<(u8, u8, bool)>> {
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    crate::support::property_runner().run(
        &(0_u8..=64, 1_u8..=3, proptest::bool::ANY),
        |(extra, missing, reverse)| {
            let (full, partial) = if reverse { (9, 12) } else { (12, 9) };
            let terminals = vec![kiosk(full, "Gateway"), kiosk(partial, "Gateway")];
            let longer: Vec<_> = (1..=3 + u32::from(extra)).collect();
            let shorter: Vec<_> = (1..=3).filter(|id| *id != u32::from(missing)).collect();
            let snapshot = cached(
                UexEnvironment::Live,
                [
                    goods(),
                    EndpointData::Terminals(terminals),
                    prices(full, TradeSide::Buy, NOW, &longer).map_err(|error| {
                        proptest::test_runner::TestCaseError::fail(error.to_string())
                    })?,
                    prices(partial, TradeSide::Buy, NOW, &shorter).map_err(|error| {
                        proptest::test_runner::TestCaseError::fail(error.to_string())
                    })?,
                ],
            );
            let resolver =
                TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
            let decision = resolver.resolve(
                LocationEvidence::Complete("Gateway"),
                &shop,
                &[unique(1), unique(2), unique(3)],
            );
            proptest::prop_assert_eq!(decision, TerminalDecision::Resolved(TerminalId(full)));
            Ok(())
        },
    )
}

#[test]
fn r_ocr_8__a_tied_spelling_has_the_same_authority_in_both_catalogue_orders() {
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let choose = |text, display, alias: &str, reverse| {
        let first = kiosk(9, display).with_location_names(vec![alias.to_owned()]);
        let second = kiosk(12, display);
        let terminals = if reverse {
            vec![second, first]
        } else {
            vec![first, second]
        };
        let snapshot = cached(
            UexEnvironment::Live,
            [
                goods(),
                EndpointData::Terminals(terminals),
                prices(9, TradeSide::Buy, NOW, &[1, 2]).unwrap(),
                prices(12, TradeSide::Buy, NOW, &[1, 2, 3]).unwrap(),
            ],
        );
        TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default()).resolve(
            LocationEvidence::Complete(text),
            &shop,
            &[unique(1), unique(2), unique(3)],
        )
    };
    let display = "Spaceport cargo warehouse and surface trading centre";
    for reverse in [true, false] {
        assert!(matches!(
            choose("MIC-L?", "MIC-L1", "MIC-L15", reverse),
            TerminalDecision::Ambiguous(items) if items.len() == 2
        ));
        assert_eq!(
            choose(display, display, &format!("{display}s"), reverse),
            TerminalDecision::Resolved(TerminalId(12))
        );
    }
}
