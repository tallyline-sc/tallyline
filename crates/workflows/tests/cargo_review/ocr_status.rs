// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent status entry and exact-value approval on stored OCR rows.

use super::{At, fixture};
use std::num::NonZeroU8;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_reference_data::api::ReferenceDataCache;
use tallyline_reference_data::api::model::{
    CachedReference, EndpointData, StatusLevel, StatusLevels,
};
use tallyline_reporting::api::model::Deviation;
use tallyline_shared_kernel::api::model::{Timestamp, TradeSide};
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::{OcrDecision, OcrDraftError};

fn level(code: NonZeroU8) -> StatusLevel {
    StatusLevel {
        code,
        name: format!("Level {code}"),
        short_name: format!("L{code}"),
        abbreviation: code.to_string(),
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_val_7_r_ui_12__status_uses_the_saved_side_and_never_changes_the_explicit_quantity() {
    let dir = tempfile::tempdir().expect("private directory");
    let draft = super::saved_in(&dir).expect("saved draft");
    let path = dir.path().join("test.db");
    let id = fixture::IRON;
    let at = Timestamp::from_seconds(1_100);
    let mut store = SqliteReferenceCache::open(&path).expect("review database");
    let policy = super::default_reviewer();
    let code = |value| NonZeroU8::new(value).expect("positive code");
    let mut levels = StatusLevels {
        buy: vec![level(code(7))],
        sell: vec![level(code(7))],
    };
    let side = match draft.key.side() {
        TradeSide::Buy => &mut levels.buy,
        TradeSide::Sell => &mut levels.sell,
    };
    *side = vec![level(code(1)), level(code(3)), level(code(4))];
    store
        .commit_refresh(&CachedReference::new(
            fixture::NOW,
            EndpointData::StatusLevels(levels),
        ))
        .expect("vocabulary");
    let snapshot = super::refresh(&path, &draft, "1000", fixture::NOW).expect("refresh");
    let enter = |value| OcrDecision::SetStatus {
        id,
        value: code(value),
        policy: &policy,
        snapshot: &snapshot,
    };
    assert!(matches!(
        store.apply_ocr_decision(&draft, enter(7), &At(at)),
        Err(OcrDraftError::Invalid)
    ));
    let change = OcrDecision::CorrectStock(id, Some("54".parse().expect("stock")));
    let quantity = store
        .apply_ocr_decision(&draft, change, &At(at))
        .expect("quantity");
    let selected = store
        .apply_ocr_decision(&quantity, enter(1), &At(at))
        .expect("out of stock");
    assert_eq!(selected.choices[&id].stock, quantity.choices[&id].stock);
    assert_eq!(selected.choices[&id].status, NonZeroU8::new(1));
    let rows = selected
        .comparisons(&policy, &snapshot, at)
        .expect("compare");
    let shown = rows[&id].status().expect("assessment");
    assert_eq!(shown.reference(), NonZeroU8::new(4));
    assert_eq!(shown.deviation(), Deviation::Major);
    let confirm = OcrDecision::ConfirmStatus {
        shown: &shown,
        policy: &policy,
        snapshot: &snapshot,
    };
    let approved = store
        .apply_ocr_decision(&selected, confirm, &At(at))
        .expect("confirm");
    assert!(approved.status_confirmed(id, &rows[&id]));
    assert!(matches!(
        store.apply_ocr_decision(&approved, confirm, &At(at)),
        Err(OcrDraftError::Invalid)
    ));
    let changed = store
        .apply_ocr_decision(&approved, OcrDecision::CorrectStock(id, None), &At(at))
        .expect("clear quantity");
    drop(store);
    let mut store = SqliteReferenceCache::open(&path).expect("reopen");
    let reopened = store.open_ocr(changed.id).expect("read").expect("saved");
    assert!(reopened.status_confirmed(id, &rows[&id]));
    let minor = store
        .apply_ocr_decision(&reopened, enter(3), &At(at))
        .expect("minor difference");
    assert!(minor.review.major_statuses.is_empty());
    assert_eq!(
        minor.comparisons(&policy, &snapshot, at).expect("compare")[&id]
            .status()
            .expect("minor")
            .deviation(),
        Deviation::Minor
    );
    assert!(matches!(
        store.apply_ocr_decision(&minor, confirm, &At(at)),
        Err(OcrDraftError::Conflict)
    ));
    let cleared = store
        .apply_ocr_decision(&minor, OcrDecision::ClearStatus(id), &At(at))
        .expect("clear status");
    assert_eq!(cleared.choices[&id].status, None);
    assert_eq!(cleared.choices[&id].price, draft.choices[&id].price);
    let newer = super::refresh(&path, &cleared, "1300", at).expect("refresh");
    assert_ne!(snapshot, newer);
    assert!(matches!(
        store.apply_ocr_decision(&cleared, enter(1), &At(at)),
        Err(OcrDraftError::Conflict)
    ));
}
