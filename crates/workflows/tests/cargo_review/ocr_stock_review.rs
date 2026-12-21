// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stock approvals follow the displayed reference and the exact working amount.

use super::{At, fixture};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_game::api::model::EnvironmentMapping;
use tallyline_reporting::api::ManualReviewer;
use tallyline_reporting::api::model::{Deviation, StockSettings};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::{OcrDecision, OcrDraftError};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_val_7_r_ui_12__stock_approval_requires_current_evidence_and_survives_only_unchanged_stock() {
    let dir = tempfile::tempdir().expect("private directory");
    let draft = super::saved_in(&dir).expect("saved draft");
    let path = dir.path().join("test.db");
    let id = fixture::IRON;
    let at = Timestamp::from_seconds(1_100);
    let mut store = SqliteReferenceCache::open(&path).expect("review database");
    let policy = ManualReviewer::new(
        EnvironmentMapping::default(),
        StockSettings::default(),
        None,
    );
    let current = super::refresh(&path, &draft, "1000", fixture::NOW).expect("refresh");
    let rows = draft.comparisons(&policy, &current, at).expect("compare");
    let minor = rows[&id].stock().expect("original quantity");
    let confirm = |shown| OcrDecision::ConfirmStock {
        shown,
        policy: &policy,
        snapshot: &current,
    };
    assert!(matches!(
        store.apply_ocr_decision(&draft, confirm(&minor), &At(at)),
        Err(OcrDraftError::Invalid)
    ));
    let change = OcrDecision::CorrectStock(id, Some("123".parse().expect("quantity")));
    let changed = store
        .apply_ocr_decision(&draft, change, &At(at))
        .expect("change amount");
    let rows = changed.comparisons(&policy, &current, at).expect("major");
    let stock = rows[&id].stock().expect("stock");
    assert_eq!(stock.deviation(), Some(Deviation::Major));
    store
        .apply_ocr_decision(&changed, confirm(&stock), &At(at))
        .expect("approve");
    drop(store);
    let mut store = SqliteReferenceCache::open(&path).expect("restart");
    let saved = store.open_ocr(draft.id).expect("read").expect("draft");
    assert!(saved.stock_confirmed(id, &rows[&id]));
    assert!(!saved.price_confirmed(id, &rows[&id]));
    let cleared = store
        .apply_ocr_decision(&saved, OcrDecision::CorrectPrice(id, None), &At(at))
        .expect("clear price");
    assert!(cleared.stock_confirmed(id, &rows[&id]));
    let source = cleared.choices[&id].sources[0];
    let zero = store
        .apply_ocr_decision(&cleared, OcrDecision::ChooseStock(id, source), &At(at))
        .expect("choose zero");
    assert!(zero.review.major_stocks.is_empty());
    let restored = store
        .apply_ocr_decision(&zero, change, &At(at))
        .expect("restore amount");
    assert!(!restored.stock_confirmed(id, &rows[&id]));
    super::refresh(&path, &restored, "1100", at).expect("changed snapshot");
    assert!(matches!(
        store.apply_ocr_decision(&restored, confirm(&stock), &At(at)),
        Err(OcrDraftError::Conflict)
    ));
}

#[test]
fn zero_and_price_approvals_survive_a_change_to_an_equal_quantity_on_another_card() {
    let dir = tempfile::tempdir().expect("private directory");
    let draft = super::saved_in(&dir).expect("saved draft");
    let path = dir.path().join("test.db");
    let id = fixture::IRON;
    let at = Timestamp::from_seconds(1_100);
    let mut store = SqliteReferenceCache::open(&path).expect("review database");
    let policy = ManualReviewer::new(
        EnvironmentMapping::default(),
        StockSettings::default(),
        None,
    );
    let snapshot = super::refresh_amounts(&path, &draft, "1000", "120", fixture::NOW)
        .expect("major deviations");
    let rows = draft.comparisons(&policy, &snapshot, at).expect("compare");
    let row = &rows[&id];
    let price = row.price().expect("price");
    let stock = row.stock().expect("zero stock");
    let confirm = OcrDecision::ConfirmStock {
        shown: &stock,
        policy: &policy,
        snapshot: &snapshot,
    };
    let priced = store
        .apply_ocr_decision(
            &draft,
            OcrDecision::ConfirmPrice {
                shown: &price,
                policy: &policy,
                snapshot: &snapshot,
            },
            &At(at),
        )
        .expect("confirm price alone");
    assert!(!priced.stock_confirmed(id, row));
    let both = store
        .apply_ocr_decision(&priced, confirm, &At(at))
        .expect("confirm zero");
    assert!(matches!(
        store.apply_ocr_decision(&both, confirm, &At(at)),
        Err(OcrDraftError::Invalid)
    ));
    let first = both.choices[&id].sources[0];
    store
        .apply_ocr_decision(&both, OcrDecision::ChooseStock(id, first), &At(at))
        .expect("another source for zero");
    drop(store);
    let mut store = SqliteReferenceCache::open(&path).expect("restart");
    let saved = store.open_ocr(draft.id).expect("read").expect("draft");
    assert_eq!(saved.review.major_stocks[&id].field.source, Some(first));
    assert!(saved.stock_confirmed(id, row));
    assert!(saved.price_confirmed(id, row));
    let edited = store
        .apply_ocr_decision(
            &saved,
            OcrDecision::CorrectStock(id, Some("1".parse().expect("one SCU"))),
            &At(at),
        )
        .expect("different quantity");
    assert!(edited.price_confirmed(id, row));
    assert!(edited.review.major_stocks.is_empty());
    assert!(matches!(
        store.apply_ocr_decision(&edited, confirm, &At(at)),
        Err(OcrDraftError::Conflict)
    ));
}
