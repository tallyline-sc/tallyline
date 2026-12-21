// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional sizes in complete card evidence for one editable report.

#[path = "cargo_review/comparison.rs"]
mod comparison;
#[path = "cargo_review/fixture.rs"]
mod fixture;
#[path = "cargo_review/group.rs"]
mod group;
#[path = "cargo_review/localisation.rs"]
mod localisation;
#[path = "cargo_review/observations.rs"]
mod observations;
#[path = "cargo_review/pyro_gateway.rs"]
mod pyro_gateway;
mod support;

use fixture::capture;
use tallyline_game::api::model::{GameCommodityNames, LocalisedCommodity};
use tallyline_recognition::api::model::{
    CargoFinding, FieldDecision, LocationEvidence, NameEvidence, SendThreshold,
};
use tallyline_shared_kernel::api::model::{CommodityId, ContainerSize};
use tallyline_workflows::api;

#[test]
fn the_original_card_index_survives_clipping_and_screen_order() {
    let report = fixture::draft().unwrap();
    let original = report.clone();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let cards = vec![
        (fixture::card(160.), NameEvidence::Complete("Gold")),
        (fixture::card(95.), NameEvidence::Complete("Iron")),
        (fixture::card(30.), NameEvidence::Complete("Gold")),
    ];
    let page = fixture::read(
        1,
        cards,
        &[("16", 136., 76.), ("32", 136., 141.), ("8", 124., 76.)],
    )
    .unwrap();
    let result = api::review_cargo(&context, &[page]).unwrap();
    let gold = result.row(&context, report.rows()[0].id()).unwrap();
    let field = gold.reading().field().unwrap();
    assert_eq!(
        field.proposal().unwrap(),
        &[ContainerSize::Scu8, ContainerSize::Scu16]
    );
    assert!(gold.reading().findings().is_empty());
    assert_eq!(field.observations().len(), 1);
    let source = field.observations()[0].source();
    assert_eq!(source.capture(), capture(1));
    assert_eq!(source.card_index(), 2);
    assert_eq!(gold.reading().confidence().unwrap().score(), 0.75);
    assert_eq!(gold.reading().eligible_sizes(), None);
    assert!(gold.deviation().is_none());
    let iron = result.row(&context, report.rows()[1].id()).unwrap();
    assert_eq!(
        iron.reading().field().unwrap().proposal().unwrap(),
        &[ContainerSize::Scu32]
    );
    assert!(iron.reading().findings().is_empty());
    assert_eq!(report, original);
}

#[test]
fn stray_or_partly_clipped_digits_cannot_validate_an_apparently_complete_set() {
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    for lines in [
        &[("8 16", 136., 76.)][..],
        &[("8", 124., 76.), ("16", 136., 76.), ("32", 141.5, 76.)],
        &[("8", 40., 76.), ("16", 136., 76.)][..],
        &[("8", 124., 71.), ("16", 136., 80.)],
        &[("8", 124., 76.), ("16", 136., 76.), ("32", 137., 82.)],
        &[("8", 124., 76.), ("16", 136., 76.), ("16", 136., 76.)],
        &[("8", 124., 76.), ("1b", 136., 76.)],
        &[
            ("8", 124., 76.),
            ("16", 136., 76.),
            ("SHOP QUANTITY", 124., 76.),
        ],
        &[],
    ] {
        let page = fixture::gold_page(1, lines).unwrap();
        let result = api::review_cargo(&context, &[page]).unwrap();
        let reading = result
            .row(&context, report.rows()[0].id())
            .unwrap()
            .reading();
        assert!(reading.field().is_none(), "{lines:?}");
        assert!(matches!(
            reading.findings(),
            [(_, CargoFinding::Unreadable)]
        ));
        assert_eq!(reading.confidence().unwrap().score(), 0.30);
    }
}

#[test]
fn two_captures_keep_their_own_card_and_disagree_without_selecting_a_winner() {
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1, 2]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let second = fixture::read(
        2,
        vec![
            (fixture::card(160.), NameEvidence::Complete("Gold")),
            (fixture::card(95.), NameEvidence::Complete("Gold")),
        ],
        &[("32", 136., 141.)],
    )
    .unwrap();
    let first = fixture::gold_page(1, &[("8", 124., 76.), ("16", 136., 76.)]).unwrap();
    let result = api::review_cargo(&context, &[second, first]).unwrap();
    let id = report.rows()[0].id();
    let reading = result.row(&context, id).unwrap().reading();
    let field = reading.field().unwrap();
    assert_eq!(field.decision(), FieldDecision::Ambiguous);
    assert_eq!(field.proposal(), None);
    assert!(reading.findings().is_empty());
    assert_eq!(reading.eligible_sizes(), None);
    let sources: Vec<_> = field
        .observations()
        .iter()
        .map(|value| {
            (
                value.source().capture(),
                value.source().card_index(),
                value.value().as_slice(),
            )
        })
        .collect();
    assert_eq!(
        sources,
        [
            (
                capture(1),
                0,
                &[ContainerSize::Scu8, ContainerSize::Scu16][..]
            ),
            (capture(2), 1, &[ContainerSize::Scu32][..]),
        ]
    );
    assert!(result.row(&context, report.rows()[1].id()).is_none());
    let mut changed = report.clone();
    changed.add_commodity(CommodityId(77)).unwrap();
    let edited = fixture::context(&changed, &group, &snapshot).unwrap();
    assert!(result.row(&edited, id).is_none());
    let single = fixture::group(&[1]).unwrap();
    let regrouped = fixture::context(&report, &single, &snapshot).unwrap();
    assert!(result.row(&regrouped, id).is_none());
    let mut stricter = context.clone();
    stricter.threshold = SendThreshold::new(0.9).unwrap();
    assert!(result.row(&stricter, id).is_none());
}

#[test]
fn the_current_catalogue_and_name_evidence_determine_which_row_can_show_sizes() {
    let mut report = fixture::draft().unwrap();
    let fuel = report.add_commodity(CommodityId(104)).unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let mut context = fixture::context(&report, &group, &snapshot).unwrap();
    let page = fixture::read(
        1,
        vec![
            (
                fixture::card(30.),
                NameEvidence::Complete("Carburant hydrogène"),
            ),
            (fixture::card(95.), NameEvidence::Continuation("Iron")),
        ],
        &[("8", 124., 76.), ("16", 136., 76.), ("32", 136., 141.)],
    )
    .unwrap();
    let pages = [page];
    assert!(
        api::review_cargo(&context, &pages)
            .unwrap()
            .row(&context, fuel)
            .is_none()
    );
    let spellings = GameCommodityNames::new(
        [(LocalisedCommodity::HydrogenFuel, "Carburant hydrogène")].into_iter(),
    )
    .unwrap();
    context.localised = Some(&spellings);
    let proposals = api::review_cargo(&context, &pages).unwrap();
    assert!(proposals.row(&context, fuel).is_some());
    assert!(proposals.row(&context, report.rows()[1].id()).is_none());
    let english = fixture::context(&report, &group, &snapshot).unwrap();
    assert!(proposals.row(&english, fuel).is_none());
}

#[test]
fn an_empty_buy_strip_needs_a_complete_inventory_prompt_for_omission() {
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let prompt = LocationEvidence::Complete("SELECT LOCATION");
    let uncertain = LocationEvidence::Uncertain("SELECT LOCATION");
    let id = report.rows()[0].id();
    for (selector, draw, omitted) in [
        (prompt, fixture::blank as fn(u32, u32) -> u32, true),
        (uncertain, fixture::blank, false),
        (LocationEvidence::Complete("Depot"), fixture::blank, false),
        (prompt, fixture::pixel, false),
        (prompt, fixture::broken, false),
    ] {
        let page = fixture::shop(
            1,
            vec![(fixture::card(30.), NameEvidence::Complete("Gold"))],
            &[],
            selector,
            draw,
        )
        .unwrap();
        let result = api::review_cargo(&context, &[page]).unwrap();
        let reading = result.row(&context, id).unwrap().reading();
        assert_eq!(reading.eligible_sizes(), None);
        assert!(reading.field().is_none());
        assert_eq!(reading.findings().is_empty(), omitted);
        assert_eq!(reading.confidence().is_none(), omitted);
    }
}

#[test]
fn a_contradiction_reaching_an_adjacent_partial_card_is_still_evidence() {
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let context = fixture::context(&report, &group, &snapshot).unwrap();
    let page = fixture::read(
        1,
        vec![
            (fixture::card(95.), NameEvidence::Complete("Gold")),
            (fixture::card(155.), NameEvidence::Complete("Iron")),
        ],
        &[("32", 136., 143.5), ("16", 136., 149.)],
    )
    .unwrap();
    let result = api::review_cargo(&context, &[page]).unwrap();
    let reading = result
        .row(&context, report.rows()[0].id())
        .unwrap()
        .reading();
    assert!(matches!(
        reading.findings(),
        [(_, CargoFinding::Unreadable)]
    ));
    assert!(reading.field().is_none());
}
