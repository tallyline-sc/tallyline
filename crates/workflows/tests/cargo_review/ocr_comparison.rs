// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local comparisons use the saved decisions and the original channel binding.

#[path = "ocr_field_evidence.rs"]
mod field_evidence;
#[path = "ocr_retyping.rs"]
mod retyping;
#[path = "ocr_selection.rs"]
mod selection;
#[path = "ocr_status.rs"]
mod status;
#[path = "ocr_stock_review.rs"]
mod stock_review;
#[path = "ocr_saved_versions.rs"]
mod versions;

use super::{At, admit, corrected_sheet, database, fixture};
use crate::support;
use tallyline_adapter_files::api::PanelCopies;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_game::api::model::EnvironmentMapping;
use tallyline_reference_data::api::ReferenceDataCache;
use tallyline_reference_data::api::model::{
    CachedReference, EndpointData, PricePrior, PriorProvenance, PriorValues, TerminalPriors,
};
use tallyline_reporting::api::ManualReviewer;
use tallyline_reporting::api::model::{Deviation, StockSettings};
use tallyline_shared_kernel::api::model::{Timestamp, UexEnvironment};
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::{OcrDecision, OcrDraft, OcrDraftError};
use tempfile::TempDir;

pub(super) fn default_reviewer() -> ManualReviewer {
    ManualReviewer::new(
        EnvironmentMapping::default(),
        StockSettings::default(),
        None,
    )
}

fn saved() -> Result<OcrDraft, String> {
    let dir = tempfile::tempdir().map_err(|error| format!("private directory: {error:?}"))?;
    saved_in(&dir)
}

fn saved_in(dir: &TempDir) -> Result<OcrDraft, String> {
    let mut store = database(dir.path()).map_err(|error| format!("working database: {error:?}"))?;
    admit(&mut store, dir.path(), 1, fixture::NOW)
        .map_err(|error| format!("registered capture: {error:?}"))?;
    let mut copies = PanelCopies::new(dir.path().join("panels"), 1024, |_| Some(1_000_000))
        .map_err(|error| format!("panel store: {error:?}"))?;
    let mut sheet = corrected_sheet()?;
    let source = sheet
        .review()
        .observations()
        .first()
        .and_then(|row| row.cards().get(1))
        .ok_or("second card")?
        .source();
    assert!(sheet.choose_stock(fixture::IRON, source));
    assert!(
        sheet.correct_price(
            fixture::IRON,
            Some(
                "2700.5"
                    .parse()
                    .map_err(|error| format!("decimal price: {error:?}"))?
            )
        )
    );
    let evidence = sheet.draft_evidence().ok_or("missing evidence")?;
    let staged = evidence
        .stage(&mut copies)
        .map_err(|error| format!("staged pairs: {error:?}"))?;
    let id = store
        .create_ocr(&staged, &copies, fixture::NOW)
        .map_err(|error| format!("saved draft: {error:?}"))?;
    store
        .open_ocr(id)
        .map_err(|error| format!("read succeeds: {error:?}"))?
        .ok_or_else(|| "stored draft missing".to_owned())
}

fn refresh(
    path: &std::path::Path,
    draft: &OcrDraft,
    price: &str,
    at: Timestamp,
) -> Result<tallyline_reference_data::api::model::ReferenceSnapshot, String> {
    refresh_amounts(path, draft, price, "10", at)
}

pub(super) fn confirm_stock(
    path: &std::path::Path,
    store: &mut SqliteReferenceCache,
    selected: &OcrDraft,
    now: &At,
) -> Result<OcrDraft, String> {
    let policy = default_reviewer();
    let snapshot = refresh_amounts(&path.join("test.db"), selected, "1000", "120", fixture::NOW)?;
    let results = selected
        .comparisons(&policy, &snapshot, now.0)
        .map_err(|error| format!("compare stock: {error:?}"))?;
    let stock = results
        .get(&fixture::IRON)
        .ok_or("missing iron row")?
        .stock()
        .ok_or("missing stock")?;
    let decision = OcrDecision::ConfirmStock {
        shown: &stock,
        policy: &policy,
        snapshot: &snapshot,
    };
    store
        .apply_ocr_decision(selected, decision, now)
        .map_err(|error| format!("confirm stock: {error:?}"))
}

pub(super) fn refresh_amounts(
    path: &std::path::Path,
    draft: &OcrDraft,
    price: &str,
    stock: &str,
    at: Timestamp,
) -> Result<tallyline_reference_data::api::model::ReferenceSnapshot, String> {
    let mut other =
        SqliteReferenceCache::open(path).map_err(|error| format!("cache writer: {error:?}"))?;
    let data = EndpointData::TerminalPriors(priors(draft, price, stock, at)?);
    other
        .commit_refresh(&CachedReference::new(at, data))
        .map_err(|error| format!("persist reference: {error:?}"))?;
    let records = other
        .load()
        .map_err(|error| format!("cached records: {error:?}"))?;
    support::snapshot_records(records, UexEnvironment::Live)
        .map_err(|error| format!("snapshot: {error}"))
}

fn priors(
    draft: &OcrDraft,
    price: &str,
    stock: &str,
    at: Timestamp,
) -> Result<TerminalPriors, String> {
    let prior = PricePrior::new(
        fixture::IRON,
        draft.key.side(),
        PriorValues {
            price: price.parse().map_err(|_| "invalid price")?,
            stock: stock.parse().map_err(|_| "invalid stock")?,
            status: std::num::NonZeroU8::new(4),
            container_sizes: Vec::new(),
        },
        PriorProvenance {
            game_version: "4.9".to_owned(),
            modified_at: at,
        },
    )
    .map_err(|_| "invalid prior")?;
    TerminalPriors::new(draft.key.terminal(), vec![prior]).map_err(|_| "invalid priors".to_owned())
}

#[test]
fn compares_only_saved_values_at_the_time_of_review() {
    let mut draft = saved().expect("saved draft");
    let priors = priors(&draft, "1000", "10", fixture::NOW).expect("unique priors");
    let snapshot = fixture::snapshot_with(Some(priors)).expect("reference snapshot");
    let reviewer = default_reviewer();
    let at = Timestamp::from_seconds(1_100);
    let compared = draft
        .comparisons(&reviewer, &snapshot, at)
        .expect("same mapping");
    let iron = &compared[&fixture::IRON];
    let price = iron.price().expect("price comparison");
    assert_eq!(price.reference_age_millis(), Some(100_000));
    assert_eq!(price.deviation(), Some(Deviation::Major));
    assert_eq!(
        iron.stock().expect("stock comparison").deviation(),
        Some(Deviation::Minor)
    );
    let choices = draft.choices.get_mut(&fixture::IRON).expect("selected row");
    choices.price = None;
    choices.stock = None;
    assert!(
        !draft
            .comparisons(&reviewer, &snapshot, at)
            .expect("same mapping")
            .contains_key(&fixture::IRON)
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_val_7__only_a_current_major_price_confirmation_survives_restart() {
    let dir = tempfile::tempdir().expect("private directory");
    let draft = saved_in(&dir).expect("saved draft");
    let path = dir.path().join("test.db");
    let mut store = SqliteReferenceCache::open(&path).expect("review database");
    let policy = default_reviewer();
    let at = Timestamp::from_seconds(1_100);
    let old = refresh(&path, &draft, "1000", fixture::NOW).expect("refresh prices");
    let displayed = draft
        .comparisons(&policy, &old, at)
        .expect("displayed prices");
    let shown = displayed[&fixture::IRON].price().expect("shown price");
    assert_eq!(shown.deviation(), Some(Deviation::Major));
    let stale = OcrDecision::ConfirmPrice {
        shown: &shown,
        policy: &policy,
        snapshot: &old,
    };
    let current = refresh(&path, &draft, "1100", at).expect("refresh prices");
    assert!(matches!(
        store.apply_ocr_decision(&draft, stale, &At(at)),
        Err(OcrDraftError::Conflict)
    ));
    let updated = draft
        .comparisons(&policy, &current, at)
        .expect("new prices");
    let iron = &updated[&fixture::IRON];
    let price = iron.price().expect("updated price");
    assert_eq!(price.deviation(), Some(Deviation::Major));
    assert!(!draft.price_confirmed(fixture::IRON, iron));
    let confirm = OcrDecision::ConfirmPrice {
        shown: &price,
        policy: &policy,
        snapshot: &current,
    };
    store
        .apply_ocr_decision(&draft, confirm, &At(at))
        .expect("confirm the updated price");
    drop(store);
    let mut other = SqliteReferenceCache::open(&path).expect("reopen database");
    let saved = other
        .open_ocr(draft.id)
        .expect("read draft")
        .expect("draft");
    let checked = saved
        .comparisons(&policy, &current, at)
        .expect("saved prices");
    assert!(saved.price_confirmed(fixture::IRON, &checked[&fixture::IRON]));
    let id = fixture::IRON;
    let first = saved.choices[&id].sources[0];
    let second = saved.choices[&id].sources[1];
    let changed = other
        .apply_ocr_decision(&saved, OcrDecision::ChoosePrice(id, first), &At(at))
        .expect("replace the typed price");
    assert!(changed.review.major_prices.is_empty());
    let latest = changed
        .comparisons(&policy, &current, at)
        .expect("price review");
    let shown = latest[&id].price().expect("changed price");
    let confirmed = other
        .apply_ocr_decision(
            &changed,
            OcrDecision::ConfirmPrice {
                shown: &shown,
                policy: &policy,
                snapshot: &current,
            },
            &At(at),
        )
        .expect("confirm the new amount");
    let stocked = other
        .apply_ocr_decision(&confirmed, OcrDecision::ChooseStock(id, first), &At(at))
        .expect("stock from first card");
    assert!(stocked.price_confirmed(id, &latest[&id]));
    let equal = other
        .apply_ocr_decision(&stocked, OcrDecision::ChoosePrice(id, second), &At(at))
        .expect("same price from second card");
    assert_eq!(
        equal.choices[&id].price.expect("price").source,
        Some(second)
    );
    assert!(equal.price_confirmed(id, &latest[&id]));
    let cleared_stock = other
        .apply_ocr_decision(&equal, OcrDecision::CorrectStock(id, None), &At(at))
        .expect("clear stock");
    assert!(cleared_stock.price_confirmed(id, &latest[&id]));
    let cleared = other
        .apply_ocr_decision(&cleared_stock, OcrDecision::CorrectPrice(id, None), &At(at))
        .expect("remove the approved price");
    assert_eq!(cleared.choices[&id].price, None);
    assert!(!cleared.review.major_prices.contains_key(&id));
    let restored = other
        .apply_ocr_decision(&cleared, OcrDecision::ChoosePrice(id, first), &At(at))
        .expect("select a new card");
    assert!(!restored.price_confirmed(id, &latest[&id]));
}

#[test]
fn refuses_a_changed_mapping_and_a_mismatch_on_any_page() {
    let mut draft = saved().expect("saved draft");
    let snapshot = fixture::prices().expect("price references");
    let channel = draft.key.environment();
    let mapping = EnvironmentMapping::default().with_environment(channel, UexEnvironment::Ptu);
    let changed = ManualReviewer::new(mapping.clone(), StockSettings::default(), None);
    assert!(
        draft
            .comparisons(&changed, &snapshot, fixture::NOW)
            .is_err()
    );
    let reviewer = default_reviewer();
    let page = draft.pages.last_mut().expect("stored page");
    page.image = tallyline_capture::api::model::ImportedCapture::from_folder(
        page.image.origin(),
        tallyline_capture::api::model::FolderEvidence {
            from_path: Some(channel),
            ..tallyline_capture::api::model::FolderEvidence::default()
        },
        &mapping,
    );
    assert!(
        draft
            .comparisons(&reviewer, &snapshot, fixture::NOW)
            .is_err()
    );
}
