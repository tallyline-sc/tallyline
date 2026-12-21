// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual value changes invalidate an earlier price confirmation.

use super::{At, fixture, refresh, saved_in};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_game::api::model::EnvironmentMapping;
use tallyline_reporting::api::ManualReviewer;
use tallyline_reporting::api::model::StockSettings;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::OcrDecision;

#[test]
fn retyping_a_previously_approved_price_needs_a_new_confirmation() {
    let dir = tempfile::tempdir().expect("private directory");
    let draft = saved_in(&dir).expect("saved draft");
    let path = dir.path().join("test.db");
    let mut other = SqliteReferenceCache::open(&path).expect("review database");
    let at = Timestamp::from_seconds(1_100);
    let id = fixture::IRON;
    let current = refresh(&path, &draft, "1100", at).expect("refresh prices");
    let policy = ManualReviewer::new(
        EnvironmentMapping::default(),
        StockSettings::default(),
        None,
    );
    let latest = draft
        .comparisons(&policy, &current, at)
        .expect("saved comparison");
    let shown = latest[&id].price().expect("price assessment");
    let approved = other
        .apply_ocr_decision(
            &draft,
            OcrDecision::ConfirmPrice {
                shown: &shown,
                policy: &policy,
                snapshot: &current,
            },
            &At(at),
        )
        .expect("approve the price");
    assert!(approved.price_confirmed(id, &latest[&id]));
    let amount = approved.choices[&id].price.expect("approved price").value;
    let changed = other
        .apply_ocr_decision(
            &approved,
            OcrDecision::CorrectPrice(id, Some("3456".parse().expect("price"))),
            &At(at),
        )
        .expect("manually replace the approved price");
    assert!(!changed.review.major_prices.contains_key(&id));
    other
        .apply_ocr_decision(
            &changed,
            OcrDecision::CorrectPrice(id, Some(amount)),
            &At(at),
        )
        .expect("enter the original price again");
    drop(other);
    let mut store = SqliteReferenceCache::open(&path).expect("reopen after correction");
    let final_draft = store
        .open_ocr(draft.id)
        .expect("read")
        .expect("saved draft");
    let final_price = final_draft.choices[&id].price.expect("manual price");
    assert_eq!((final_price.value, final_price.source), (amount, None));
    assert!(!final_draft.price_confirmed(id, &latest[&id]));
}
