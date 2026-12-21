// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal choices from supplied inventory text and the visible shop assortment.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

#[path = "assortment.rs"]
mod assortment;

use super::catalogue::{NOW, cached};
use super::shop::Detector;
use tallyline_recognition::api::model::{
    LayoutRefusal, ListViewport, LocationEvidence, NameDecision, ShopReading, TerminalDecision,
    TerminalResolutionSettings,
};
use tallyline_recognition::api::{self, TerminalResolver};
use tallyline_reference_data::api::model::{
    EndpointData, NameSettings, Terminal, TerminalText, UexEnvironment,
};
use tallyline_shared_kernel::api::model::TerminalId;

#[test]
fn r_ocr_8__masked_location_readings_keep_nearby_labels_without_choosing() {
    use tallyline_recognition::api::model::LocationHints;

    let panels = super::panels().unwrap();
    let snapshot = cached(
        UexEnvironment::Live,
        [EndpointData::Terminals(vec![
            kiosk(5, "MIC-L5"),
            kiosk(1, "MIC-L1"),
        ])],
    );
    let hints = panels.location_hints(&snapshot, |image| {
        assert!(std::ptr::eq(image, panels.location().raster()));
        Some("MIC-L1".to_owned())
    });
    assert_eq!(
        hints,
        LocationHints::Candidates(vec![TerminalId(1), TerminalId(5)])
    );
}

#[test]
fn r_ocr_8__masked_location_failures_never_reveal_partial_or_private_text() {
    use tallyline_recognition::api::model::LocationHints;

    let panels = super::panels().unwrap();
    let snapshot = cached(UexEnvironment::Live, []);
    let read = |text| panels.location_hints(&snapshot, |_| text);
    for input in ["", "SELECT LOCATION", "private ship", "MIC-L1"] {
        assert_eq!(read(Some(input.to_owned())), LocationHints::Unknown);
    }
    assert_eq!(read(Some("a".repeat(4097))), LocationHints::LimitExceeded);
    assert_eq!(read(None), LocationHints::Unavailable);
}

pub(super) fn kiosk(id: u32, name: &str) -> Terminal {
    Terminal::new(
        TerminalId(id),
        TerminalText {
            name: "Cargo office".into(),
            nickname: "Desk".into(),
            display_name: name.into(),
            location: String::new(),
        },
        true,
    )
    .with_location_names(vec!["Stanton".into(), "ArcCorp".into(), "Area18".into()])
}

fn shop(lines: &[(&str, f64)]) -> Result<ShopReading, LayoutRefusal> {
    let panels = super::panels().map_err(|_| LayoutRefusal::Viewport)?;
    let viewport = ListViewport::new(30., 190., 50)?;
    let cards = [
        super::card(46., 74.),
        super::card(88., 116.),
        super::card(130., 159.),
    ];
    api::assess_layout(&panels, viewport, &cards)?.read_shop(&panels, &mut Detector(lines))
}

#[test]
fn r_ocr_8__a_shared_display_name_without_assortments_requires_selection() {
    let snapshot = cached(
        UexEnvironment::Live,
        [EndpointData::Terminals(vec![
            kiosk(12, "Pyro Gateway"),
            kiosk(9, "Pyro Gateway"),
        ])],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let result = resolver.resolve(
        LocationEvidence::Complete("PYRO GATEWAY"),
        &shop(&[("IN STOCK", 34.)]).unwrap(),
        &[const { NameDecision::Unmatched }; 3],
    );
    assert!(matches!(result, TerminalDecision::Ambiguous(candidates)
        if candidates.iter().map(|item| item.terminal()).collect::<Vec<_>>()
            == [TerminalId(9), TerminalId(12)]
    ));
}

#[test]
fn r_ocr_8__a_single_location_still_requires_side_specific_confirmation() {
    let snapshot = cached(
        UexEnvironment::Live,
        [EndpointData::Terminals(vec![kiosk(9, "TDD")])],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN DEMAND", 34.)]).unwrap();
    let read = |text| {
        resolver.resolve(
            LocationEvidence::Complete(text),
            &shop,
            &[const { NameDecision::Unmatched }; 3],
        )
    };
    assert_eq!(read("Area18"), TerminalDecision::NoReference(TerminalId(9)));
    assert_eq!(read("TDD"), TerminalDecision::NoReference(TerminalId(9)));
    assert_eq!(read("Cargo office"), TerminalDecision::Unknown);
    assert_eq!(read("Desk"), TerminalDecision::Unknown);
    assert_eq!(read("Caterpillar"), TerminalDecision::Unknown);
}

#[test]
fn r_ocr_8__an_unreadable_location_suffix_keeps_neighbours_and_excludes_placeholders() {
    let snapshot = cached(
        UexEnvironment::Live,
        [EndpointData::Terminals(vec![
            kiosk(5, "MIC-L5"),
            kiosk(1, "MIC-L1"),
            kiosk(7, "SELECT LOCATION"),
            kiosk(8, "Orbituary"),
        ])],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN DEMAND", 34.)]).unwrap();
    let read = |text| {
        resolver.resolve(
            LocationEvidence::Complete(text),
            &shop,
            &[const { NameDecision::Unmatched }; 3],
        )
    };
    let damaged = read("MIC-L?");
    assert!(
        matches!(&damaged, TerminalDecision::Ambiguous(candidates)
            if candidates.iter().map(|item| item.terminal()).collect::<Vec<_>>()
                == [TerminalId(1), TerminalId(5)]
        ),
        "{damaged:?}"
    );
    assert_eq!(read("mic-l5"), TerminalDecision::NoReference(TerminalId(5)));
    assert_eq!(
        read("ORBITUARV"),
        TerminalDecision::NoReference(TerminalId(8))
    );
    let strict =
        TerminalResolutionSettings::default().with_names(NameSettings::new(10_000, 300).unwrap());
    assert_eq!(
        TerminalResolver::new(&snapshot, NOW, strict).resolve(
            LocationEvidence::Complete("ORBITUARV"),
            &shop,
            &[const { NameDecision::Unmatched }; 3],
        ),
        TerminalDecision::Unknown
    );
    assert_eq!(
        read("SELECT   LOCATION"),
        TerminalDecision::NoInventorySelected
    );
    assert_eq!(
        read("SELECT LOCATION"),
        TerminalDecision::NoInventorySelected
    );
    assert_eq!(read(""), TerminalDecision::Unknown);
}

#[test]
fn only_a_complete_inventory_prompt_identifies_the_missing_selection() {
    let snapshot = cached(UexEnvironment::Live, []);
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN DEMAND", 34.)]).unwrap();
    let resolve = |evidence| resolver.resolve(evidence, &shop, &[]);
    for text in [
        "SELECT LOCATION",
        "  Select \t LOCATION  ",
        "select\nlocation",
    ] {
        assert_eq!(
            resolve(LocationEvidence::Complete(text)),
            TerminalDecision::NoInventorySelected
        );
        assert_eq!(
            resolve(LocationEvidence::Uncertain(text)),
            TerminalDecision::Unknown
        );
    }
    for text in [
        "",
        "  ",
        "SELECT",
        "SELECT LOCAT?ON",
        "[!] SELECT LOCATION",
        "MIC-L2",
    ] {
        assert_eq!(
            resolve(LocationEvidence::Complete(text)),
            TerminalDecision::Unknown
        );
    }
}

#[test]
fn a_misread_inventory_prompt_cannot_match_a_catalogue_or_refinery_entry() {
    let snapshot = cached(
        UexEnvironment::Live,
        [EndpointData::Terminals(vec![kiosk(7, "SELECT LOCATION")])],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN DEMAND", 34.)]).unwrap();
    let damaged = LocationEvidence::Complete("SELECT LOCATlON");
    assert_eq!(
        resolver.resolve(damaged, &shop, &[]),
        TerminalDecision::Unknown
    );
    let empty = cached(UexEnvironment::Live, []);
    let only_refinery = TerminalResolver::new(&empty, NOW, TerminalResolutionSettings::default())
        .with_refinery_labels(UexEnvironment::Live, &["SELECT LOCATION"]);
    assert_eq!(
        only_refinery.resolve(damaged, &shop, &[]),
        TerminalDecision::Unknown
    );
}

#[test]
fn r_ocr_8__only_exclusive_refinery_labels_are_set_aside() {
    let snapshot = cached(
        UexEnvironment::Live,
        [EndpointData::Terminals(vec![kiosk(9, "TDD")])],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default())
        .with_refinery_labels(
            UexEnvironment::Live,
            &["Shubin refinery", "TDD", "SELECT LOCATION"],
        );
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let read = |text| {
        resolver.resolve(
            LocationEvidence::Complete(text),
            &shop,
            &[const { NameDecision::Unmatched }; 3],
        )
    };
    assert_eq!(
        read("SHUBIN REFINERY"),
        TerminalDecision::UnsupportedRefinery
    );
    assert_eq!(read("TDD"), TerminalDecision::NoReference(TerminalId(9)));
    assert_eq!(
        read("SELECT LOCATION"),
        TerminalDecision::NoInventorySelected
    );
    assert_eq!(read(&"X".repeat(4097)), TerminalDecision::LimitExceeded);
    let ptu = cached(UexEnvironment::Ptu, []);
    let other = TerminalResolver::new(&ptu, NOW, TerminalResolutionSettings::default())
        .with_refinery_labels(UexEnvironment::Live, &["Shubin refinery"]);
    assert_eq!(
        other.resolve(LocationEvidence::Complete("Shubin refinery"), &shop, &[]),
        TerminalDecision::Unknown
    );
}

#[test]
fn r_ocr_8__uncertainty_keeps_neighbours_and_cannot_reject_an_entire_capture() {
    let snapshot = cached(
        UexEnvironment::Live,
        [EndpointData::Terminals(vec![
            kiosk(9, "MIC-L1"),
            kiosk(12, "MIC-L5"),
        ])],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default())
        .with_refinery_labels(UexEnvironment::Live, &["Shubin refinery"]);
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let read = |text| {
        resolver.resolve(
            LocationEvidence::Uncertain(text),
            &shop,
            &[const { NameDecision::Unmatched }; 3],
        )
    };
    assert!(matches!(read("MIC-L1"), TerminalDecision::Ambiguous(items)
        if items.iter().map(|item| item.terminal()).collect::<Vec<_>>() == [TerminalId(9), TerminalId(12)]
    ));
    assert_eq!(read("Shubin refinery"), TerminalDecision::Unknown);
}

#[test]
fn r_ocr_8__no_partial_set_is_used_after_a_location_limit() {
    let many = (1..=129).map(|id| kiosk(id, "Gateway")).collect();
    let snapshot = cached(UexEnvironment::Live, [EndpointData::Terminals(many)]);
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    assert_eq!(
        resolver.resolve(
            LocationEvidence::Complete("Gateway"),
            &shop,
            &[const { NameDecision::Unmatched }; 3]
        ),
        TerminalDecision::LimitExceeded
    );
}

#[test]
fn r_ocr_8__a_separator_inside_a_location_does_not_create_two_more_locations() {
    let terminal =
        kiosk(9, "TDD").with_location_names(vec!["Stanton".into(), "Habitat / 7".into()]);
    let snapshot = cached(
        UexEnvironment::Live,
        [EndpointData::Terminals(vec![terminal])],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let read = |text| {
        resolver.resolve(
            LocationEvidence::Complete(text),
            &shop,
            &[const { NameDecision::Unmatched }; 3],
        )
    };
    assert_eq!(
        read("Habitat / 7"),
        TerminalDecision::NoReference(TerminalId(9))
    );
    assert_eq!(read("Habitat"), TerminalDecision::Unknown);
    assert_eq!(read("7"), TerminalDecision::Unknown);
}

#[test]
fn r_ocr_8__near_identical_labels_of_one_terminal_still_refer_to_one_identity() {
    let terminal = kiosk(9, "Spaceport cargo warehouse and surface trading centre")
        .with_location_names(vec![
            "Spaceport cargo warehouse and surface trading centres".into(),
        ]);
    let snapshot = cached(
        UexEnvironment::Live,
        [EndpointData::Terminals(vec![terminal])],
    );
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default());
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let result = resolver.resolve(
        LocationEvidence::Complete("Spaceport cargo warehouse and surface trading centre"),
        &shop,
        &[const { NameDecision::Unmatched }; 3],
    );
    assert_eq!(result, TerminalDecision::NoReference(TerminalId(9)));
}

#[test]
fn r_ocr_8__spelling_limits_apply_to_each_original_label() {
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let read = |size| {
        let terminal =
            kiosk(9, "TDD").with_location_names(vec!["Station".into(), "x".repeat(size)]);
        let snapshot = cached(
            UexEnvironment::Live,
            [EndpointData::Terminals(vec![terminal])],
        );
        TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default()).resolve(
            LocationEvidence::Complete("Station"),
            &shop,
            &[const { NameDecision::Unmatched }; 3],
        )
    };
    assert_eq!(read(4096), TerminalDecision::NoReference(TerminalId(9)));
    assert_eq!(read(4097), TerminalDecision::LimitExceeded);
}

#[test]
fn r_ocr_8__unstructured_compound_locations_require_a_refresh_before_automatic_decisions() {
    let old = Terminal::new(
        TerminalId(7),
        TerminalText {
            name: "Trade Centre".into(),
            nickname: "Desk".into(),
            display_name: "TDD".into(),
            location: "Stanton / Area18".into(),
        },
        true,
    );
    let snapshot = cached(UexEnvironment::Live, [EndpointData::Terminals(vec![old])]);
    let resolver = TerminalResolver::new(&snapshot, NOW, TerminalResolutionSettings::default())
        .with_refinery_labels(UexEnvironment::Live, &["Area18"]);
    let shop = shop(&[("IN STOCK", 34.)]).unwrap();
    let result = resolver.resolve(
        LocationEvidence::Complete("Area18"),
        &shop,
        &[const { NameDecision::Unmatched }; 3],
    );
    assert_eq!(result, TerminalDecision::Unknown);
    assert_eq!(snapshot.terminals("Area18").len(), 1);
}
