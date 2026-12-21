// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Classify saved originals independently of the current selection.

use super::{fixture, saved};

#[test]
fn working_values_distinguish_typed_selected_and_unset_readings() {
    use tallyline_workflows::api::model::ReadingCheck;

    let mut draft = saved().expect("saved draft");
    let row = draft.choices.get(&fixture::IRON).expect("working row");
    assert_eq!(
        ReadingCheck::working(row.price.as_ref()),
        ReadingCheck::Entered
    );
    assert_eq!(
        ReadingCheck::working(row.stock.as_ref()),
        ReadingCheck::Unassessed
    );

    let row = draft.choices.get_mut(&fixture::IRON).expect("working row");
    row.price = None;
    row.stock = None;
    assert_eq!(
        ReadingCheck::working(row.price.as_ref()),
        ReadingCheck::Unset
    );
    assert_eq!(
        ReadingCheck::working(row.stock.as_ref()),
        ReadingCheck::Unset
    );
}

#[test]
fn original_checks_distinguish_zero_missing_and_distinct_price_hypotheses() {
    use tallyline_workflows::api::model::{
        FieldCandidate, FieldMatch, NumericReading, PriceToken, ReadingCheck, ReadingIssue,
    };

    let mut draft = saved().expect("saved draft");
    let card = draft
        .pages
        .iter_mut()
        .flat_map(|page| &mut page.cards)
        .next()
        .expect("original");
    card.row.quantity.value = Ok("0".parse().expect("quantity"));
    card.row.price.value = Ok("0".parse().expect("price"));
    assert_eq!(card.stock_check().check, ReadingCheck::Unassessed);
    assert_eq!(card.price_check().check, ReadingCheck::ZeroPrice);
    card.row.quantity.value = Err(ReadingIssue::Missing);
    card.numbers.quantity = FieldMatch::Missing;
    assert_eq!(card.stock_check().check, ReadingCheck::Correct);

    let read = |value: &str| NumericReading::Candidates {
        raw: Some(value.parse().expect("price")),
        substituted: None,
        confusable_positions: Vec::new(),
    };
    card.row.price.value = Err(ReadingIssue::Currency);
    card.numbers.price = FieldMatch::Single(FieldCandidate {
        line: 0,
        corners: [[0.0; 2]; 4],
        reading: PriceToken::Ambiguous {
            as_read: read("9123"),
            without_glyph: read("123"),
        },
    });
    let price = card.price_check();
    assert_eq!(price.check, ReadingCheck::Select);
    let amounts: Vec<_> = price.alternatives.iter().map(ToString::to_string).collect();
    assert_eq!(amounts, ["9123", "123"]);
}

#[test]
fn an_uncertain_zero_is_visible_for_correction_but_not_selectable_as_stock() {
    use tallyline_workflows::api::model::{
        FieldCandidate, FieldMatch, NumericReading, QuantityBoundary, QuantityToken, ReadingCheck,
        ReadingIssue,
    };

    let mut draft = saved().expect("saved draft");
    let card = draft
        .pages
        .iter_mut()
        .flat_map(|page| &mut page.cards)
        .next()
        .expect("original");
    let zero = "0".parse().expect("zero");
    card.numbers.quantity = FieldMatch::Single(FieldCandidate {
        line: 1,
        corners: [[0.0; 2]; 4],
        reading: QuantityToken {
            reading: NumericReading::Candidates {
                raw: None,
                substituted: Some(zero),
                confusable_positions: vec![0],
            },
            boundary: QuantityBoundary::Intact,
        },
    });
    let stock = card.numbers.literal_quantity();
    assert_eq!(stock, Err(ReadingIssue::Digits));
    card.row.quantity.value = stock;
    let review = card.stock_check();
    assert_eq!(review.check, ReadingCheck::Correct);
    assert_eq!(review.alternatives, [zero]);
    assert_eq!(card.selectable_stock(), None);
    card.row.quantity.value = Ok(zero);
    assert_eq!(card.selectable_stock(), None);
}

#[test]
fn stock_alternatives_exclude_duplicates_and_truncated_amounts_but_keep_zero() {
    use tallyline_workflows::api::model::{
        FieldCandidate, FieldMatch, NumericReading, QuantityBoundary, QuantityToken, ReadingCheck,
        ReadingIssue,
    };

    let mut draft = saved().expect("saved draft");
    let card = draft
        .pages
        .iter_mut()
        .flat_map(|page| &mut page.cards)
        .next()
        .expect("original");
    let stock = |line, value: &str, boundary| FieldCandidate {
        line,
        corners: [[0.0; 2]; 4],
        reading: QuantityToken {
            reading: NumericReading::Candidates {
                raw: Some(value.parse().expect("stock")),
                substituted: None,
                confusable_positions: Vec::new(),
            },
            boundary,
        },
    };
    card.row.quantity.value = Err(ReadingIssue::Multiple);
    card.numbers.quantity = FieldMatch::Ambiguous(vec![
        stock(1, "0", QuantityBoundary::Intact),
        stock(2, "15", QuantityBoundary::ExcludedLeadingGroup),
        stock(3, "0", QuantityBoundary::Intact),
    ]);
    let single = card.stock_check();
    assert_eq!(single.check, ReadingCheck::Correct);
    assert_eq!(single.alternatives, ["0".parse().expect("zero")]);
    if let FieldMatch::Ambiguous(boxes) = &mut card.numbers.quantity {
        boxes.push(stock(4, "7", QuantityBoundary::Intact));
    }
    let choice = card.stock_check();
    assert_eq!(choice.check, ReadingCheck::Select);
    let regions: Vec<_> = choice.areas.iter().map(|area| area.index).collect();
    assert_eq!(regions, [0, 2, 3]);
    assert_eq!(
        choice.alternatives,
        ["0".parse().expect("zero"), "7".parse().expect("seven")]
    );
}
