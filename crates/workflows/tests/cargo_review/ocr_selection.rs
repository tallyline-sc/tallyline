// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved field selections keep their own origin across independent local decisions.

use super::{At, fixture, saved_in};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp};
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::{OcrDecision, OcrDraftError};

#[test]
fn a_new_source_changes_only_its_working_field_and_survives_restart() {
    let dir = tempfile::tempdir().expect("private directory");
    let draft = saved_in(&dir).expect("saved draft");
    let path = dir.path().join("test.db");
    let mut store = SqliteReferenceCache::open(&path).expect("review database");
    let id = fixture::IRON;
    let original = &draft.choices[&id];
    let first = original.sources[0];
    let second = original.sources[1];
    let choice = OcrDecision::ChoosePrice(id, first);
    let at = Timestamp::from_seconds(1_100);
    let priced = store
        .apply_ocr_decision(&draft, choice, &At(at))
        .expect("replace the typed price with a reading");
    let price = priced.choices[&id].price.expect("price");
    assert_eq!(price.source, Some(first));
    assert_eq!(price.value.to_string(), "2800");
    assert_eq!(priced.choices[&id].stock, original.stock);
    assert_eq!(priced.review.revision, 1);
    let stock = OcrDecision::ChooseStock(id, first);
    assert!(matches!(
        store.apply_ocr_decision(&draft, stock, &At(at)),
        Err(OcrDraftError::Conflict)
    ));
    assert!(matches!(
        store.apply_ocr_decision(&priced, choice, &At(at)),
        Err(OcrDraftError::Invalid)
    ));
    let changed = store
        .apply_ocr_decision(&priced, stock, &At(at))
        .expect("choose the zero from the other card");
    assert_eq!(changed.review.revision, 2);
    drop(store);
    let mut other = SqliteReferenceCache::open(&path).expect("reopen");
    let saved = other.open_ocr(draft.id).expect("read").expect("draft");
    let row = &saved.choices[&id];
    assert_eq!(row.price, Some(price));
    assert_eq!(row.stock.expect("stock").value.to_string(), "0");
    assert_eq!(row.stock.expect("stock").source, Some(first));
    assert_eq!(original.stock.expect("initial stock").source, Some(second));
    assert_eq!(row.sources, original.sources);
    assert_eq!(saved.observed_at, draft.observed_at);
    assert_eq!(saved.review, changed.review);
    assert_eq!(saved.pages.len(), draft.pages.len());
    for (after, before) in saved.pages.iter().zip(&draft.pages) {
        assert_eq!(after.digest, before.digest);
        assert_eq!(after.cards, before.cards);
        assert_eq!(after.version, before.version);
    }
}

#[test]
fn a_changed_displayed_page_cannot_supply_a_new_price() {
    let dir = tempfile::tempdir().expect("private directory");
    let mut draft = saved_in(&dir).expect("saved draft");
    let path = dir.path().join("test.db");
    let mut store = SqliteReferenceCache::open(&path).expect("review database");
    let id = fixture::IRON;
    let first = draft.choices[&id].sources[0];
    let choice = OcrDecision::ChoosePrice(id, first);
    let at = Timestamp::from_seconds(1_100);
    let page = draft
        .pages
        .iter_mut()
        .find(|p| p.image.origin().id == first.capture)
        .expect("first page");
    page.digest = tallyline_reporting::api::model::ImageHash::new([7; 32]);
    assert!(matches!(
        store.apply_ocr_decision(&draft, choice, &At(at)),
        Err(OcrDraftError::Conflict)
    ));
    let saved = store.open_ocr(draft.id).expect("read").expect("draft");
    assert_eq!(saved.review, draft.review);
    assert_eq!(saved.choices, draft.choices);
}

#[test]
fn corrections_keep_typed_zero_distinct_from_clearing_and_leave_the_cards_intact() {
    let dir = tempfile::tempdir().expect("private directory");
    let draft = saved_in(&dir).expect("saved draft");
    let path = dir.path().join("test.db");
    let mut store = SqliteReferenceCache::open(&path).expect("review database");
    let id = fixture::IRON;
    let at = Timestamp::from_seconds(1_100);
    let price = "1234.5".parse().expect("price");
    let zero = "0".parse().expect("stock");
    let row = &draft.choices[&id];
    let stock = row.stock.expect("stock");
    assert!(stock.source.is_some());
    for invalid in [
        OcrDecision::CorrectPrice(id, Some("0".parse().expect("zero"))),
        OcrDecision::CorrectStock(CommodityId(u32::MAX), Some(zero)),
        OcrDecision::CorrectStock(id, Some(stock.value)),
    ] {
        assert!(matches!(
            store.apply_ocr_decision(&draft, invalid, &At(at)),
            Err(OcrDraftError::Invalid)
        ));
    }
    let corrected = store
        .apply_ocr_decision(&draft, OcrDecision::CorrectPrice(id, Some(price)), &At(at))
        .expect("correct price");
    assert_eq!(corrected.choices[&id].stock, row.stock);
    let changed = store
        .apply_ocr_decision(
            &corrected,
            OcrDecision::CorrectStock(id, Some("12.5".parse().expect("stock"))),
            &At(at),
        )
        .expect("change the literal stock");
    let saved = store
        .apply_ocr_decision(&changed, OcrDecision::CorrectStock(id, Some(zero)), &At(at))
        .expect("enter zero");
    let updated = &saved.choices[&id];
    let actual = updated.price.expect("saved price");
    assert_eq!((actual.value, actual.source), (price, None));
    let actual = updated.stock.expect("saved zero");
    assert_eq!((actual.value, actual.source), (zero, None));
    let clear = OcrDecision::CorrectStock(id, None);
    assert!(matches!(
        store.apply_ocr_decision(&corrected, clear, &At(at)),
        Err(OcrDraftError::Conflict)
    ));
    let cleared = store
        .apply_ocr_decision(&saved, clear, &At(at))
        .expect("clear stock");
    assert!(matches!(
        store.apply_ocr_decision(&cleared, clear, &At(at)),
        Err(OcrDraftError::Invalid)
    ));
    drop(store);
    let mut other = SqliteReferenceCache::open(&path).expect("reopen");
    let reopened = other.open_ocr(draft.id).expect("read").expect("draft");
    assert_eq!(reopened.review.revision, 4);
    assert_eq!(reopened.choices[&id].price, updated.price);
    assert_eq!(reopened.choices[&id].stock, None);
    assert_eq!(reopened.choices[&id].sources, row.sources);
    for (before, after) in draft.pages.iter().zip(&reopened.pages) {
        assert_eq!(before.cards, after.cards);
        assert_eq!(before.digest, after.digest);
    }
}
