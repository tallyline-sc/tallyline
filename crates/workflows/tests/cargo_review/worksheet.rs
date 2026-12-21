// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Price and stock decisions against the original observations.

use super::{TERMINAL, fixture, page, queue, select};
use std::sync::Arc;
use tallyline_workflows::api::model::SelectedShop;

#[test]
fn the_worksheet_keeps_price_and_stock_from_separate_original_cards() -> Result<(), String> {
    use tallyline_reporting::api::model::GroupingWindow;

    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let lower = select(
        &mut queue,
        1,
        &snapshot,
        page(&[(160, 282)], "SHOP QUANTITY")?,
    )?;
    let upper = select(&mut queue, 2, &snapshot, page(&[(38, 160)], "IN STOCK x")?)?;
    let mut sheet =
        SelectedShop::worksheet(&[&lower, &upper], GroupingWindow::default(), fixture::NOW)
            .ok_or("checked group")?;
    assert!(sheet.draft_evidence().is_none());
    assert_eq!(sheet.key().terminal(), TERMINAL);
    assert_eq!(sheet.group().observed_at(), lower.source().time().instant());
    let [iron] = sheet.review().observations() else {
        return Err("one commodity".into());
    };
    let [first, second] = iron.cards() else {
        return Err("two cards".into());
    };
    let (price, stock) = (first.source(), second.source());
    assert!(sheet.price(fixture::IRON).is_none());
    assert!(sheet.stock(fixture::IRON).is_none());
    assert!(sheet.choose_price(fixture::IRON, price));
    assert!(sheet.choose_stock(fixture::IRON, stock));
    assert!(!sheet.choose_stock(fixture::ARGON, stock));
    assert!(sheet.stock(fixture::ARGON).is_none());
    let chosen = sheet.price(fixture::IRON).ok_or("chosen price")?;
    assert_eq!(chosen.source(), Some(price));
    assert_eq!(chosen.value(), "2800".parse().unwrap());
    let chosen = sheet.stock(fixture::IRON).ok_or("chosen quantity")?;
    assert_eq!(chosen.source(), Some(stock));
    assert_eq!(chosen.value(), "0".parse().unwrap());
    assert!(!sheet.clear_price(fixture::IRON, stock));
    assert!(!sheet.correct_price(fixture::IRON, Some("0".parse().unwrap())));
    assert_eq!(sheet.price(fixture::IRON).unwrap().source(), Some(price));
    assert!(sheet.correct_price(fixture::IRON, Some("2700.5".parse().unwrap())));
    assert!(!sheet.clear_price(fixture::IRON, price));
    let corrected = sheet.price(fixture::IRON).ok_or("manual correction")?;
    assert_eq!(corrected.value(), "2700.5".parse().unwrap());
    assert_eq!(corrected.source(), None);
    assert_eq!(sheet.stock(fixture::IRON).unwrap().source(), Some(stock));
    assert!(sheet.correct_stock(fixture::IRON, Some("12".parse().unwrap())));
    assert_eq!(sheet.stock(fixture::IRON).unwrap().source(), None);
    assert!(sheet.correct_stock(fixture::IRON, None));
    assert!(sheet.stock(fixture::IRON).is_none());
    assert!(!sheet.correct_price(fixture::ARGON, Some("100".parse().unwrap())));
    assert_eq!(sheet.review().observations()[0].cards().len(), 2);
    Ok(())
}

fn worksheet(
    header: &'static str,
) -> Result<tallyline_workflows::api::model::ShopWorksheet, String> {
    use tallyline_reporting::api::model::GroupingWindow;
    use tallyline_shared_kernel::api::model::Timestamp;

    let snapshot = Arc::new(fixture::prices().map_err(|error| error.to_string())?);
    let mut queue = queue().map_err(|error| format!("{error:?}"))?;
    let lower = select(&mut queue, 1, &snapshot, page(&[(160, 282)], header)?)?;
    let upper = select(&mut queue, 2, &snapshot, page(&[(38, 160)], header)?)?;
    SelectedShop::worksheet(
        &[&lower, &upper],
        GroupingWindow::default(),
        Timestamp::from_seconds(1_100),
    )
    .ok_or_else(|| "checked group".into())
}

#[test]
fn the_working_price_uses_the_captured_side_and_current_review_policy() -> Result<(), String> {
    use tallyline_game::api::model::EnvironmentMapping;
    use tallyline_reference_data::api::model::PriorReferenceSource;
    use tallyline_reporting::api::ManualReviewer;
    use tallyline_reporting::api::model::{Deviation, StockSettings};
    use tallyline_shared_kernel::api::model::{Percent, UexEnvironment};

    let id = fixture::IRON;
    let mut sheet = worksheet("IN DEMAND x")?;
    let mapping = EnvironmentMapping::default();
    let reviewer = ManualReviewer::new(mapping.clone(), StockSettings::default(), None);
    assert!(sheet.compare(id, &reviewer).unwrap().is_none());
    let card = sheet.review().observations()[0].cards()[0].source();
    assert!(sheet.choose_price(id, card));
    let comparison = sheet.compare(id, &reviewer).unwrap().unwrap();
    assert_eq!(comparison.source(), Some(PriorReferenceSource::Uex));
    let price = comparison.price().unwrap();
    assert_eq!(price.row(), id);
    assert_eq!(price.reference(), Some("123.45".parse().unwrap()));
    assert_eq!(price.reference_age_millis(), Some(100_000));
    assert_eq!(price.deviation(), Some(Deviation::Major));
    for (entered, expected) in [("154.32", Deviation::Major), ("154.31", Deviation::Minor)] {
        assert!(sheet.correct_price(id, Some(entered.parse().unwrap())));
        let checked = sheet.compare(id, &reviewer).unwrap().unwrap();
        assert_eq!(checked.price().unwrap().deviation(), Some(expected));
    }
    let strict = ManualReviewer::new(
        mapping.clone(),
        StockSettings::default(),
        Some(Percent::whole(20)),
    );
    let checked = sheet.compare(id, &strict).unwrap().unwrap();
    assert_eq!(checked.price().unwrap().deviation(), Some(Deviation::Major));
    let changed = ManualReviewer::new(
        mapping.with_environment(sheet.key().environment(), UexEnvironment::Ptu),
        StockSettings::default(),
        None,
    );
    assert!(sheet.compare(id, &changed).is_err());
    assert_eq!(sheet.price(id).unwrap().value(), "154.31".parse().unwrap());
    assert!(sheet.correct_price(id, None));
    assert!(sheet.compare(id, &reviewer).unwrap().is_none());
    Ok(())
}

#[test]
fn the_working_stock_keeps_zero_and_rechecks_both_fields_when_settings_change() -> Result<(), String>
{
    use tallyline_reporting::api::ManualReviewer;
    use tallyline_reporting::api::model::{Deviation, StockSettings};
    use tallyline_shared_kernel::api::model::Percent;

    let id = fixture::IRON;
    let mut sheet = worksheet("IN DEMAND x")?;
    let reviewer = ManualReviewer::new(Default::default(), StockSettings::default(), None);
    let card = sheet.review().observations()[0].cards()[1].source();
    assert!(sheet.choose_stock(id, card));
    let comparison = sheet.compare(id, &reviewer).unwrap().unwrap();
    assert!(comparison.price().is_none());
    let stock = comparison.stock().unwrap();
    assert_eq!(stock.row(), id);
    assert_eq!(stock.reference(), Some("0".parse().unwrap()));
    assert_eq!(stock.reference_age_millis(), Some(100_000));
    assert_eq!(stock.deviation(), Some(Deviation::Equal));
    assert!(sheet.correct_price(id, Some("123.45".parse().unwrap())));
    for (entered, expected) in [("17", Deviation::Major), ("16", Deviation::Minor)] {
        assert!(sheet.correct_stock(id, Some(entered.parse().unwrap())));
        let checked = sheet.compare(id, &reviewer).unwrap().unwrap();
        assert_eq!(checked.stock().unwrap().deviation(), Some(expected));
        assert_eq!(checked.price().unwrap().deviation(), Some(Deviation::Equal));
    }
    let settings = StockSettings::new(Percent::whole(10), "5".parse().unwrap()).unwrap();
    let strict = ManualReviewer::new(Default::default(), settings, None);
    let checked = sheet.compare(id, &strict).unwrap().unwrap();
    assert_eq!(checked.stock().unwrap().deviation(), Some(Deviation::Major));
    assert!(sheet.correct_stock(id, None));
    assert!(
        sheet
            .compare(id, &strict)
            .unwrap()
            .unwrap()
            .stock()
            .is_none()
    );
    Ok(())
}

#[test]
fn a_sell_prior_cannot_supply_a_buy_worksheet() -> Result<(), String> {
    use tallyline_reporting::api::ManualReviewer;
    use tallyline_reporting::api::model::{Deviation, StockSettings};

    let id = fixture::IRON;
    let mut sheet = worksheet("IN STOCK x")?;
    let reviewer = ManualReviewer::new(Default::default(), StockSettings::default(), None);
    assert!(sheet.correct_price(id, Some("123.45".parse().unwrap())));
    assert!(sheet.correct_stock(id, Some("0".parse().unwrap())));
    let result = sheet.compare(id, &reviewer).unwrap().unwrap();
    assert_eq!(result.source(), None);
    assert_eq!(
        result.price().unwrap().deviation(),
        Some(Deviation::NoReference)
    );
    assert_eq!(
        result.stock().unwrap().deviation(),
        Some(Deviation::NoReference)
    );
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_11_q_fields__a_draft_keeps_both_masked_panels_in_reading_order() -> Result<(), String> {
    use super::super::super::pyro_gateway::shop_ink::captured;
    use tallyline_reporting::api::model::GroupingWindow;

    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let (bottom, lower) = captured(1, (160, 282), "SHOP QUANTITY", &snapshot)?;
    let (top, upper) = captured(2, (38, 160), "IN STOCK x", &snapshot)?;
    let lower = select(&mut queue, 1, &snapshot, lower)?;
    let upper = select(&mut queue, 2, &snapshot, upper)?;
    let sheet = SelectedShop::worksheet(&[&lower, &upper], GroupingWindow::default(), fixture::NOW)
        .ok_or("worksheet")?;
    let evidence = sheet.draft_evidence().ok_or("missing sources")?;
    let [first, second] = evidence.pages() else {
        return Err("two captures".into());
    };
    for (page, id, pair) in [(first, 2, top), (second, 1, bottom)] {
        assert_eq!(page.source().capture(), fixture::capture(id));
        assert!(std::ptr::eq(page.panels(), pair.as_ref()));
        assert!(page.panels().requires_privacy_confirmation());
        for panel in [page.panels().shop(), page.panels().location()] {
            assert!(!panel.raster().argb().contains(&0xffff_00ff));
        }
    }
    Ok(())
}
#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_11_q_fields__the_snapshot_preserves_each_choice_and_its_alternatives() -> Result<(), String>
{
    use super::super::super::pyro_gateway::shop_ink::captured;
    use tallyline_reporting::api::model::{FieldOrigin, GroupingWindow};

    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let (_, lower) = captured(1, (160, 282), "SHOP QUANTITY", &snapshot)?;
    let (_, upper) = captured(2, (38, 160), "IN STOCK x", &snapshot)?;
    let lower = select(&mut queue, 1, &snapshot, lower)?;
    let upper = select(&mut queue, 2, &snapshot, upper)?;
    let mut sheet =
        SelectedShop::worksheet(&[&lower, &upper], GroupingWindow::default(), fixture::NOW)
            .ok_or("worksheet")?;
    let id = fixture::IRON;
    let [first, second] = sheet.review().observations()[0].cards() else {
        return Err("two cards".into());
    };
    let (price, stock) = (first.source(), second.source());
    assert!(sheet.choose_price(id, price));
    assert!(sheet.choose_stock(id, stock));
    let before = sheet.draft_evidence().ok_or("snapshot")?;
    assert!(sheet.correct_price(id, Some("2700.5".parse().unwrap())));
    let after = sheet.draft_evidence().ok_or("corrected snapshot")?;
    assert!(sheet.correct_stock(id, None));
    for evidence in [&before, &after] {
        assert_eq!(evidence.key(), sheet.key());
        assert_eq!(evidence.observed_at(), sheet.group().observed_at());
        assert_eq!(evidence.review(), sheet.review());
        let quantity = evidence.stock(id).ok_or("quantity")?;
        assert_eq!(quantity.source(), Some(stock));
        assert_eq!(quantity.origin(), FieldOrigin::Recognized);
        assert_eq!(quantity.value(), "0".parse().unwrap());
        assert!(evidence.price(fixture::ARGON).is_none());
    }
    let chosen = before.price(id).ok_or("chosen price")?;
    assert_eq!(chosen.source(), Some(price));
    assert_eq!(chosen.origin(), FieldOrigin::Recognized);
    assert_eq!(chosen.value(), "2800".parse().unwrap());
    let typed = after.price(id).ok_or("typed price")?;
    assert_eq!(typed.origin(), FieldOrigin::User);
    assert_eq!(typed.source(), None);
    assert_eq!(typed.value(), "2700.5".parse().unwrap());
    Ok(())
}

#[test]
fn a_reading_cannot_change_capture_or_fill_in_a_missing_pair() -> Result<(), String> {
    use super::super::super::pyro_gateway::shop_ink::captured;
    use tallyline_reporting::api::model::GroupingWindow;

    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let (_, lower) = captured(1, (160, 282), "SHOP QUANTITY", &snapshot)?;
    let time = tallyline_game::api::model::CaptureInstant::Certain(fixture::NOW);
    let first = fixture::capture(1);
    let second = fixture::capture(2);
    assert!(lower.scan(first, time).is_some());
    assert!(lower.scan(second, time).is_none());
    let hints = tallyline_workflows::api::model::LocationHints::Candidates(vec![TERMINAL]);
    assert!(
        tallyline_workflows::api::model::ShopTerminals::assess(
            second,
            &snapshot,
            fixture::NOW,
            &hints,
            &lower,
        )
        .is_err()
    );
    queue.admit(super::image(2, fixture::NOW));
    assert!(queue.shop_preview_source(second, &hints, &lower).is_none());
    let lower = Arc::new(lower);
    assert!(select(&mut queue, 2, &snapshot, Arc::clone(&lower)).is_err());
    let lower = select(&mut queue, 1, &snapshot, lower)?;
    let upper = select(&mut queue, 2, &snapshot, page(&[(38, 160)], "IN STOCK x")?)?;
    let sheet = SelectedShop::worksheet(&[&lower, &upper], GroupingWindow::default(), fixture::NOW)
        .ok_or("review still available")?;
    assert!(sheet.draft_evidence().is_none());
    Ok(())
}
