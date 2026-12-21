// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact short tokens and monotonic ambiguity settings.

use super::{resolve, snapshot};
use proptest::test_runner::TestError;
use tallyline_recognition::api::CommodityResolver;
use tallyline_recognition::api::model::{NameDecision, NameEvidence};
use tallyline_reference_data::api::model::{NameSettings, UexEnvironment};
use tallyline_shared_kernel::api::model::CommodityId;

#[test]
fn r_ocr_14__uncertain_distinguishing_digit_cannot_choose_even_an_exact_spelling() {
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (7, "Ship Ammunition – Size 7", true),
            (1, "Ship Ammunition – Size 1", true),
            (6, "Ship Ammunition – Size 6", true),
        ],
    );
    let resolver = CommodityResolver::new(&live, NameSettings::default());
    let name = "Ship Ammunition – Size 7";
    assert_eq!(
        resolver.resolve(NameEvidence::Complete(name)),
        NameDecision::Unique(CommodityId(7))
    );
    assert_eq!(
        resolver.resolve(NameEvidence::Uncertain(name)),
        NameDecision::Ambiguous(vec![CommodityId(1), CommodityId(6), CommodityId(7)])
    );
}

#[test]
fn r_ocr_14__a_sparse_catalogue_cannot_replace_or_supply_a_size_digit() {
    let name = "Ship Ammunition - Size 1";
    let live = snapshot(UexEnvironment::Live, &[(201, name, true)]);
    for reading in [
        "Ship Ammunition - Size 7",
        "Ship Ammunition - Size I",
        "Ship Ammunition - Size",
        "Ship Ammunition - Size 17",
    ] {
        assert_eq!(
            resolve(&live, reading),
            NameDecision::Ambiguous(vec![CommodityId(201)]),
            "{reading}"
        );
    }
    assert_eq!(resolve(&live, name), NameDecision::Unique(CommodityId(201)));
}

#[test]
fn r_ocr_14__missing_or_substituted_tokens_cannot_be_repaired_by_the_best_edit_score() {
    for (first, second, reading) in [
        ("Size 17", "Size 1", "Size 11"),
        ("Module IV", "Module XIII", "Module VI"),
        ("Canister Red", "Canister Blue", "Canister Rad"),
        ("Model 17A", "Model 1A", "Model 11A"),
        ("Size 7", "Size 11", "Size"),
    ] {
        let prefix = "Pressurised Container";
        let live = snapshot(
            UexEnvironment::Live,
            &[
                (31, &format!("{prefix} {first}"), true),
                (7, &format!("{prefix} {second}"), true),
            ],
        );
        assert_eq!(
            resolve(&live, &format!("{prefix} {reading}")),
            NameDecision::Ambiguous(vec![CommodityId(7), CommodityId(31)]),
            "distinguishing token for {reading}"
        );
    }
}

#[test]
fn r_ocr_14__settings_can_only_tighten_the_review_defaults() -> Result<(), TestError<(u16, u16)>> {
    assert_eq!(NameSettings::new(8_500, 300), Ok(NameSettings::default()));
    for (minimum, margin) in [(8499, 300), (8500, 299), (10001, 300), (8500, 10001)] {
        assert!(NameSettings::new(minimum, margin).is_err());
    }
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (3, "Pressurised Container Red", true),
            (15, "Pressurised Container Blue", true),
        ],
    );
    super::support::property_runner().run(
        &(8500_u16..=10000, 300_u16..=10000),
        |(minimum, margin)| {
            let limits = NameSettings::new(minimum, margin);
            proptest::prop_assert!(limits.is_ok());
            if let Ok(settings) = limits {
                let resolver = CommodityResolver::new(&live, settings);
                let result = resolver.resolve(NameEvidence::Complete("Pressurised Container Rad"));
                proptest::prop_assert!(!matches!(result, NameDecision::Unique(_)));
            }
            Ok(())
        },
    )
}

#[test]
fn r_ocr_14__a_common_stem_with_no_distinguishing_token_requires_a_choice_even_on_short_names() {
    for (first, second, reading) in [
        ("Size 1", "Size 7", "Size"),
        ("Module IV", "Module II", "Module ?"),
        ("Cell Red", "Cell Blue", "Cell"),
        (
            "Industrial Grade A Composite",
            "Industrial Grade B Composite",
            "Industrial Grade Composite",
        ),
    ] {
        let live = snapshot(
            UexEnvironment::Live,
            &[(9, first, true), (15, second, true)],
        );
        assert_eq!(
            resolve(&live, reading),
            NameDecision::Ambiguous(vec![CommodityId(9), CommodityId(15)]),
            "missing token for {reading}"
        );
    }
}

#[test]
fn r_ocr_14__an_inserted_grade_cannot_disappear_in_a_fuzzy_match() {
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (3, "Industrial Hydrogen Composite", true),
            (4, "Industrial I Hydrogen Composite", true),
        ],
    );
    assert_eq!(
        resolve(&live, "Industrial l Hydrogen Composite"),
        NameDecision::Ambiguous(vec![CommodityId(3), CommodityId(4)])
    );
    assert_eq!(
        resolve(&live, "Industrial Hydrogen Composite"),
        NameDecision::Unique(CommodityId(3))
    );
}

#[test]
fn r_ocr_14__a_damaged_trailing_grade_and_catalogue_order_never_decide_the_winner()
-> Result<(), TestError<(u8, bool)>> {
    super::support::property_runner().run(&(0_u8..=9, proptest::bool::ANY), |(digit, reverse)| {
        let graded = format!("Industrial Hydrogen Composite {digit}");
        let mut rows = [
            (6, "Industrial Hydrogen Composite", true),
            (4, graded.as_str(), true),
        ];
        if reverse {
            rows.reverse();
        }
        let live = snapshot(UexEnvironment::Live, &rows);
        proptest::prop_assert_eq!(
            resolve(&live, "Industrial Hydrogen Composite ?"),
            NameDecision::Ambiguous(vec![CommodityId(4), CommodityId(6)])
        );
        proptest::prop_assert_eq!(
            resolve(&live, &graded),
            NameDecision::Unique(CommodityId(4))
        );
        Ok(())
    })
}

#[test]
fn r_ocr_14__punctuation_does_not_hide_a_short_distinguishing_token() {
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (3, "Industrial Hydrogen (Raw)", true),
            (4, "Industrial Hydrogen (Ore)", true),
        ],
    );
    assert_eq!(
        resolve(&live, "Industrial Hydrogen (Rav)"),
        NameDecision::Ambiguous(vec![CommodityId(3), CommodityId(4)])
    );
}

#[test]
fn r_ocr_14__a_corrupt_final_grade_keeps_the_shorter_identity_as_an_alternative() {
    for (grade, damaged) in [("Red", "Rad"), ("17", "1?"), ("XIV", "XVI")] {
        let stem = "Industrial Hydrogen Composite";
        let graded = format!("{stem} {grade}");
        let live = snapshot(UexEnvironment::Live, &[(3, stem, true), (4, &graded, true)]);
        assert_eq!(
            resolve(&live, &format!("{stem} {damaged}")),
            NameDecision::Ambiguous(vec![CommodityId(3), CommodityId(4)])
        );
        assert_eq!(
            resolve(&live, &graded),
            NameDecision::Unique(CommodityId(4))
        );
    }
}

#[test]
fn r_ocr_14__roman_numerals_remain_protected_as_a_single_word() {
    let live = snapshot(
        UexEnvironment::Live,
        &[(1, "XXVIII", true), (2, "XXIII", true)],
    );
    assert_eq!(
        resolve(&live, "XXVII?"),
        NameDecision::Ambiguous(vec![CommodityId(1), CommodityId(2)])
    );
}
