// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source positions and unconfirmed numeric evidence for the selected group.

use super::{fixture, support};
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api::model::{
    FieldCandidate, FieldMatch, LayoutRefusal, LocationEvidence, NameDecision, NameEvidence,
    NumericReading, PriceToken, ScrollPage, ScrollThumb,
};
use tallyline_workflows::api;

fn shuffled_page(
    seed: u8,
    top: u32,
    upper: &'static str,
    lower: &'static str,
    lines: &[(&str, f64, f64)],
) -> Result<api::model::CargoPage<'static>, LayoutRefusal> {
    fixture::page(
        ScrollPage::new(
            fixture::capture(seed),
            CaptureInstant::Certain(fixture::NOW),
            ScrollThumb::new(top, top + 50, 100),
        ),
        vec![
            (fixture::card(95.), NameEvidence::Complete(lower)),
            (fixture::card(160.), NameEvidence::Complete("Argon")),
            (fixture::card(30.), NameEvidence::Complete(upper)),
        ],
        lines,
        LocationEvidence::Complete("Depot"),
        fixture::pixel,
        "IN STOCK x",
    )
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_11_q_rows__reordered_pages_keep_each_price_at_its_original_position() {
    let report = fixture::draft().expect("editable report");
    let group = fixture::group(&[1, 2]).expect("two captures");
    let snapshot = fixture::prices().expect("matching prices");
    let context = fixture::context(&report, &group, &snapshot).expect("current group");
    let pages = [
        shuffled_page(1, 50, "Gold", "Iron", &[("¤4,800/SCU", 121., 118.)]).expect("lower page"),
        shuffled_page(
            2,
            0,
            "Iron",
            "Gold",
            &[
                ("¤524/SCU", 121., 53.),
                ("657 SCU", 132., 36.),
                ("¤10/SCU", 124., 181.),
            ],
        )
        .expect("upper page"),
    ];
    let review = api::review_cargo(&context, &pages).expect("matching membership");
    let evidence = review.group(&context).expect("current comparison");
    let [iron, gold] = evidence.observations() else {
        panic!("only the two fully visible goods should be present");
    };
    assert_eq!(iron.name(), &NameDecision::Unique(fixture::IRON));
    assert_eq!(
        gold.name(),
        &NameDecision::Unique(report.rows()[0].commodity())
    );
    let [first, second] = iron.cards() else {
        panic!("both iron cards must remain visible");
    };
    assert_eq!((first.page(), first.position()), (1, 1));
    assert_eq!((second.page(), second.position()), (2, 2));
    assert_eq!(first.source().capture(), fixture::capture(2));
    assert_eq!(first.source().card_index(), 2);
    assert_eq!(second.source().capture(), fixture::capture(1));
    assert_eq!(second.source().card_index(), 0);
    let FieldMatch::Single(FieldCandidate {
        line,
        corners,
        reading:
            PriceToken::CurrencyGlyph(NumericReading::Candidates {
                raw: Some(price), ..
            }),
    }) = &first.numbers().price
    else {
        panic!("a single price with its printed currency sign");
    };
    assert_eq!(*line, 1);
    assert_eq!(
        *corners,
        [[121., 53.], [127., 53.], [127., 59.], [121., 59.]]
    );
    assert_eq!(price.to_string(), "524");
    let FieldMatch::Single(FieldCandidate { reading, .. }) = &first.numbers().quantity else {
        panic!("quantity on the upper iron card");
    };
    let NumericReading::Candidates {
        raw: Some(stock), ..
    } = &reading.reading
    else {
        panic!("a literal stock reading");
    };
    assert_eq!(stock.to_string(), "657");
    assert_eq!(second.numbers().quantity, FieldMatch::Missing);
    let FieldMatch::Single(candidate) = &second.numbers().price else {
        panic!("one price from the other page");
    };
    assert_eq!(
        candidate.corners,
        [[121., 118.], [127., 118.], [127., 124.], [121., 124.]]
    );
    let PriceToken::CurrencyGlyph(NumericReading::Candidates {
        raw: Some(price), ..
    }) = &candidate.reading
    else {
        panic!("a second literal price");
    };
    assert_eq!(price.to_string(), "4800");
    assert!(
        gold.cards()
            .iter()
            .all(|card| card.numbers().price == FieldMatch::Missing)
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_11_q_fields__a_confirmed_price_survives_competing_readings_and_a_new_page()
-> Result<(), Box<dyn std::error::Error>> {
    use tallyline_reporting::api::ReportingApplication;
    use tallyline_shared_kernel::api::model::UexEnvironment;

    let dir = tempfile::tempdir()?;
    let (store, gate) = support::stored_gate(&dir.path().join("draft.db"))?;
    let mut application = ReportingApplication::new(store, support::Fixed);
    let draft = gate.source();
    let row = draft.rows()[0].id();
    let snapshot = support::snapshot(UexEnvironment::Live)?;
    let approved = application.confirm_price(draft.id(), draft.version(), row, &snapshot)?;
    assert!(approved.rows()[0].price_confirmation().is_some());
    let first = fixture::group(&[1]).expect("first page");
    let pair = fixture::group(&[1, 2]).expect("additional page");
    let old = fixture::context(&approved, &first, &snapshot).expect("first group");
    let current = fixture::context(&approved, &pair, &snapshot).expect("extended group");
    let mut pages = vec![
        fixture::gold_page(1, &[("¤250/SCU", 121., 52.), ("?/SCU", 132., 54.)])
            .expect("two competing lines"),
    ];
    let earlier = api::review_cargo(&old, &pages).expect("original group");
    assert!(earlier.group(&current).is_none());
    pages.push(fixture::gold_page(2, &[("¤502/SCU", 121., 53.)]).expect("later scan"));
    let review = api::review_cargo(&current, &pages).expect("rechecked group");
    let group = review.group(&current).expect("matching group");
    let [gold] = group.observations() else {
        panic!("one resolved commodity")
    };
    assert_eq!(gold.cards().len(), 2);
    let first_card = gold
        .cards()
        .iter()
        .find(|card| card.source().capture() == fixture::capture(1))
        .expect("first card retained");
    let FieldMatch::Ambiguous(candidates) = &first_card.numbers().price else {
        panic!("no automatic choice between two price lines");
    };
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0].line, 1);
    assert_eq!(candidates[1].corners[0], [132., 54.]);
    assert_eq!(
        candidates[1].reading,
        PriceToken::AsRead(NumericReading::Unreadable)
    );
    assert_eq!(application.drafts()?, vec![approved]);
    Ok(())
}
