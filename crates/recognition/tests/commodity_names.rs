// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Global commodity resolution from cached environment data and card text.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

#[path = "support/catalogue.rs"]
mod catalogue;
#[path = "commodity_names/neighbours.rs"]
mod neighbours;
mod support;

use tallyline_game::api::model::{GameCommodityNames, LocalisedCommodity};
use tallyline_recognition::api::CommodityResolver;
use tallyline_recognition::api::model::{NameDecision, NameEvidence};
use tallyline_reference_data::api::model::{
    Commodity, CommodityAverages, EndpointData, NameSettings, ReferenceSnapshot, UexEnvironment,
};
use tallyline_shared_kernel::api::model::CommodityId;

fn snapshot(environment: UexEnvironment, entries: &[(u32, &str, bool)]) -> ReferenceSnapshot {
    let items = entries
        .iter()
        .map(|&(id, name, live)| {
            Commodity::new(
                CommodityId(id),
                name,
                "CODE",
                live,
                CommodityAverages::new(None, None),
            )
        })
        .collect();
    catalogue::cached(environment, [EndpointData::Commodities(items)])
}

fn resolve(snapshot: &ReferenceSnapshot, text: &str) -> NameDecision {
    CommodityResolver::new(snapshot, NameSettings::default()).resolve(NameEvidence::Complete(text))
}

#[test]
fn r_ocr_7_q_uex_names__same_name_on_two_ids_is_ambiguous_only_where_both_are_available() {
    let items = [(97, "Omnapoxy", true), (4, "Omnapoxy", false)];
    let live = snapshot(UexEnvironment::Live, &items);
    let ptu = snapshot(UexEnvironment::Ptu, &items);
    assert_eq!(
        resolve(&live, "Omnapoxy"),
        NameDecision::Unique(CommodityId(97))
    );
    assert_eq!(
        resolve(&ptu, "Omnapoxy"),
        NameDecision::Ambiguous(vec![CommodityId(4), CommodityId(97)])
    );
}

#[test]
fn r_ocr_7_q_uex_names__word_wrap_ligatures_and_the_illegal_goods_marker_keep_the_name() {
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (3, "Refined Oil", true),
            (15, "Neon", true),
            (1, "Medical Supplies", true),
        ],
    );
    for (text, id) in [
        ("  REﬁNED\n   OIL  ", 3),
        ("[!] Neon", 15),
        ("Medical\nSupplies", 1),
    ] {
        assert_eq!(resolve(&live, text), NameDecision::Unique(CommodityId(id)));
    }
}

#[test]
fn r_ocr_7_q_uex_names__a_supported_typo_is_recovered_but_unrelated_text_is_not() {
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (3, "Pressurized Ice", true),
            (15, "Neon", true),
            (1, "Medical Supplies", true),
        ],
    );
    assert_eq!(
        resolve(&live, "Pressurizcd Ice"),
        NameDecision::Unique(CommodityId(3))
    );
    for unrelated in ["[!]", "  ", "ZZZZ", "AVAILABLE CARGO SIZE", "CODE"] {
        assert_eq!(resolve(&live, unrelated), NameDecision::Unmatched);
    }
}

#[test]
fn r_ocr_7_q_uex_names__close_distinct_global_runners_up_prevent_a_silent_choice() {
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (3, "Industrial Hydrogen Composite Alpha", true),
            (15, "Industrial Hydrogen Composite Alphi", true),
            (1, "Industrial Hydrogen Composite Alphz", true),
            (9, "Hydrogen", true),
        ],
    );
    assert_eq!(
        resolve(&live, "Industrial Hydrogen Composite Alpha"),
        NameDecision::Ambiguous(vec![CommodityId(1), CommodityId(3), CommodityId(15)])
    );
}

#[test]
fn r_ocr_7_q_uex_names__word_prefix_needs_the_entire_name_block() {
    for (short, full) in [
        ("Diamond", "Diamond Laminate"),
        ("Hydrogen", "Hydrogen Fuel"),
        ("Iron", "Iron (Ore)"),
        ("Ship Ammunition", "Ship Ammunition – Size 1"),
    ] {
        let live = snapshot(UexEnvironment::Live, &[(2, short, true), (9, full, true)]);
        let resolver = CommodityResolver::new(&live, NameSettings::default());
        assert_eq!(resolve(&live, short), NameDecision::Unique(CommodityId(2)));
        assert_eq!(
            resolver.resolve(NameEvidence::Continuation(short)),
            NameDecision::Ambiguous(vec![CommodityId(2), CommodityId(9)])
        );
        assert_eq!(
            resolve(&live, &full.replacen(' ', "\n", 1)),
            NameDecision::Unique(CommodityId(9))
        );
    }
}

#[test]
fn r_ocr_7_q_uex_names__layout_splits_keep_name_letters_out_of_the_quantity() {
    let live = snapshot(
        UexEnvironment::Live,
        &[(2, "Recycled Material Composite", true)],
    );
    let resolver = CommodityResolver::new(&live, NameSettings::default());
    let prefix = "Recycled Material Compos";
    for (token, suffix) in [
        ("Recycled Material Compos0 SCUite", "ite"),
        ("Recycled Material Compos0iSCU", ""),
    ] {
        let evidence = NameEvidence::Glued {
            token,
            prefix,
            suffix,
        };
        assert_eq!(
            resolver.resolve(evidence),
            NameDecision::Unique(CommodityId(2))
        );
    }
    for token in [
        "Recycled Material Compos0/SCUite",
        "Recycled Material Compos0 SCU",
        "Other0 SCUite",
    ] {
        let evidence = NameEvidence::Glued {
            token,
            prefix,
            suffix: "ite",
        };
        assert_eq!(resolver.resolve(evidence), NameDecision::Unmatched);
    }
}

#[test]
fn r_ocr_7_q_uex_names__oversized_observation_or_catalogue_never_produces_a_partial_match() {
    let large = " ".repeat(4096);
    let live = snapshot(UexEnvironment::Live, &[(2, "Quartz", true)]);
    assert_eq!(
        resolve(&live, &format!("{large}Quartz")),
        NameDecision::LimitExceeded
    );
    let invalid = snapshot(
        UexEnvironment::Live,
        &[(2, "Quartz", true), (3, &format!("Steel{large}"), true)],
    );
    assert_eq!(resolve(&invalid, "Quartz"), NameDecision::LimitExceeded);
    let name = "X".repeat(4096);
    let costly = snapshot(
        UexEnvironment::Live,
        &[(2, "Quartz", true), (3, &name, true)],
    );
    assert_eq!(resolve(&costly, &name), NameDecision::LimitExceeded);
}

#[test]
fn r_ocr_7_q_uex_names__localised_aliases_compete_with_english_by_id_in_the_same_environment() {
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (2, "Quartz", true),
            (9, "Hydrogen", true),
            (1, "Scrap", false),
        ],
    );
    let aliases = [
        (CommodityId(2), "Quarz"),
        (CommodityId(9), "Quartz"),
        (CommodityId(1), "Quarz"),
    ];
    let resolver = CommodityResolver::new(&live, NameSettings::default()).with_localised(&aliases);
    assert_eq!(
        resolver.resolve(NameEvidence::Complete("Quarz")),
        NameDecision::Unique(CommodityId(2))
    );
    assert_eq!(
        resolver.resolve(NameEvidence::Complete("Quartz")),
        NameDecision::Ambiguous(vec![CommodityId(2), CommodityId(9)])
    );
    assert_eq!(
        resolver.resolve(NameEvidence::Complete("Hydrogen")),
        NameDecision::Unique(CommodityId(9))
    );
}

#[test]
fn r_ocr_7_q_uex_names__a_partial_second_line_keeps_a_dictionary_prefix_open() {
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (2, "Ship Ammunition", true),
            (9, "Ship Ammunition – Size 1", true),
        ],
    );
    for text in [
        "Ship Ammunition\n–",
        "Ship Ammunition\r\n?",
        "Ship Ammunition –",
    ] {
        assert_eq!(
            resolve(&live, text),
            NameDecision::Ambiguous(vec![CommodityId(2), CommodityId(9)])
        );
    }
}

#[test]
fn r_ocr_7_q_uex_names__word_internal_wraps_compete_with_whole_words() {
    let live = snapshot(UexEnvironment::Live, &[(2, "Iron", true)]);
    assert_eq!(
        resolve(&live, "Ir\non"),
        NameDecision::Unique(CommodityId(2))
    );
    let both = snapshot(
        UexEnvironment::Live,
        &[(2, "Iron", true), (9, "Ir On", true)],
    );
    assert_eq!(
        resolve(&both, "Ir\non"),
        NameDecision::Ambiguous(vec![CommodityId(2), CommodityId(9)])
    );
    let sizes = snapshot(
        UexEnvironment::Live,
        &[(2, "Size 17", true), (9, "Size 1", true)],
    );
    assert_eq!(
        resolve(&sizes, "Size 1\n7"),
        NameDecision::Ambiguous(vec![CommodityId(2), CommodityId(9)])
    );
}

#[test]
fn r_ocr_7_q_uex_names_r_ocr_14__the_size_token_is_part_of_the_name_before_quantity_parsing() {
    let live = snapshot(
        UexEnvironment::Live,
        &[
            (2, "Ship Ammunition – Size 1", true),
            (9, "Ship Ammunition – Size 7", true),
        ],
    );
    let resolver = CommodityResolver::new(&live, NameSettings::default());
    let prefix = "Ship Ammunition\n– Size 1 ";
    let reading = |token| NameEvidence::Glued {
        token,
        prefix,
        suffix: "",
    };
    assert_eq!(
        resolver.resolve(reading("Ship Ammunition\n– Size 1 12,000 SCU")),
        NameDecision::Unique(CommodityId(2))
    );
    let suspect = NameEvidence::Glued {
        token: "Ship Ammunition – Size 17 SCU",
        prefix: "Ship Ammunition – Size 1",
        suffix: "",
    };
    assert_ne!(
        resolver.resolve(suspect),
        NameDecision::Unique(CommodityId(2))
    );
}

#[test]
fn r_ocr_7_q_uex_names__even_a_short_prefix_with_an_unreadable_line_needs_selection() {
    let live = snapshot(
        UexEnvironment::Live,
        &[(2, "Iron", true), (9, "Iron (Ore)", true)],
    );
    assert_eq!(
        resolve(&live, "Iron\n??"),
        NameDecision::Ambiguous(vec![CommodityId(2), CommodityId(9)])
    );
}

#[test]
fn r_ocr_7_q_localized__a_game_name_needs_the_expected_english_name_and_active_identity() {
    let labels = GameCommodityNames::new(
        [(LocalisedCommodity::HydrogenFuel, "Carburant hydrogène")].into_iter(),
    )
    .unwrap();
    let resolve_name = |environment, id, name| {
        let data = snapshot(environment, &[(41, "Hydrogen", true), (id, name, false)]);
        CommodityResolver::new(&data, NameSettings::default())
            .with_game_names(&labels)
            .resolve(NameEvidence::Complete("Carburant hydrogène"))
    };
    assert_eq!(
        resolve_name(UexEnvironment::Ptu, 104, "Hydrogen Fuel"),
        NameDecision::Unique(CommodityId(104))
    );
    for (environment, id, english) in [
        (UexEnvironment::Live, 104, "Hydrogen Fuel"),
        (UexEnvironment::Ptu, 104, "Hydrogen Plus"),
        (UexEnvironment::Ptu, 105, "Hydrogen Fuel"),
    ] {
        assert_eq!(
            resolve_name(environment, id, english),
            NameDecision::Unmatched
        );
    }
}
