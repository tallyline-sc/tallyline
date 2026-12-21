// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Persistence of a staged worksheet and its original page evidence.

#[path = "ocr_comparison.rs"]
mod comparison;
#[path = "ocr_decisions.rs"]
mod decisions;
#[path = "ocr_grouping.rs"]
mod grouping;
#[path = "draft_integrity.rs"]
mod integrity;
#[path = "ocr_merge.rs"]
mod merge;
#[path = "panel_usage.rs"]
mod panel_usage;
#[path = "ocr_split.rs"]
mod split;

use super::{corrected_sheet, evidence, fixture};
use crate::comparison::image;
use std::path::Path;
use std::time::UNIX_EPOCH;
use tallyline_adapter_files::api::{self as files, PanelCopies};
use tallyline_adapter_storage::api::model::{
    DecodeClaim, FileObservation, OriginalPresence, RegisterRetention,
};
use tallyline_adapter_storage::api::{SqliteReferenceCache, StorageError};
use tallyline_reference_data::api::ReferenceDataCache;
use tallyline_reference_data::api::model::{CachedReference, EndpointData, GameVersions};
use tallyline_reporting::api::ReportRepository;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_workflows::api::model::{OcrDraftError, OcrPanelKey};
use tallyline_workflows::api::{EventOutbox, OcrDraftStore, OutboxKind, PanelCopyStore};

struct At(Timestamp);

impl tallyline_shared_kernel::api::Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

fn admit(
    store: &mut SqliteReferenceCache,
    root: &Path,
    seed: u8,
    at: Timestamp,
) -> Result<(), StorageError> {
    register_image(store, root, seed, image(seed, at))
}

fn register_image(
    store: &mut SqliteReferenceCache,
    root: &Path,
    seed: u8,
    imported: tallyline_capture::api::model::ImportedCapture,
) -> Result<(), StorageError> {
    let claim = store.reserve_decode(FileObservation {
        id: imported.origin().id,
        path: &root.join(format!("private-original-{seed}.png")),
        size: 100,
        modified: UNIX_EPOCH,
        observed: fixture::NOW,
    })?;
    let DecodeClaim::Acquired(permit) = claim else {
        return Err(StorageError::InvalidCache);
    };
    store.commit_capture(permit, imported)
}

fn versions() -> CachedReference {
    CachedReference::new(
        fixture::NOW,
        EndpointData::GameVersions(GameVersions {
            live: "4.9".to_owned(),
            ptu: None,
        }),
    )
}

fn database(root: &Path) -> Result<SqliteReferenceCache, StorageError> {
    let mut store = SqliteReferenceCache::open(root.join("test.db"))?;
    store.commit_refresh(&versions())?;
    admit(&mut store, root, 2, fixture::NOW)?;
    Ok(store)
}

#[test]
fn one_masked_page_reopens_without_claiming_another_queue_image() {
    use super::{queue, select, shop_ink};
    use std::sync::Arc;
    use tallyline_reporting::api::model::GroupingWindow;
    use tallyline_workflows::api::model::SelectedShop;

    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let mut store = database(path).unwrap();
    admit(&mut store, path, 1, fixture::NOW).unwrap();
    let mut queue = queue().unwrap();
    let snapshot = Arc::new(fixture::prices().unwrap());
    let (_, preview) = shop_ink::captured(2, (38, 160), "IN STOCK x", &snapshot).unwrap();
    let page = select(&mut queue, 2, &snapshot, preview).unwrap();
    let mut sheet =
        SelectedShop::worksheet(&[&page], GroupingWindow::default(), fixture::NOW).unwrap();
    let card = sheet.review().observations()[0].cards()[0].source();
    assert!(sheet.choose_stock(fixture::IRON, card));
    let draft = sheet.draft_evidence().unwrap();
    let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
    let staged = draft.stage(&mut copies).unwrap();
    let id = store.create_ocr(&staged, &copies, fixture::NOW).unwrap();
    drop(store);
    let mut reopened = SqliteReferenceCache::open(path.join("test.db")).unwrap();
    let report = reopened.open_ocr(id).unwrap().unwrap();
    assert_eq!(report.pages.len(), 1);
    let saved = &report.pages[0];
    assert_eq!(saved.image.origin().id, fixture::capture(2));
    let panels = copies
        .load_pair(fixture::capture(2), saved.digest, &saved.geometry)
        .unwrap();
    assert_eq!(&panels.shop, draft.pages()[0].panels().shop().raster());
    assert_eq!(
        &panels.location,
        draft.pages()[0].panels().location().raster()
    );
    let choice = &report.choices[&fixture::IRON];
    assert!(choice.price.is_none());
    assert_eq!(
        choice.stock.unwrap().source.unwrap().capture,
        fixture::capture(2)
    );
    let mut remaining = Vec::new();
    reopened
        .restore_captures(|capture| {
            remaining.push(capture.origin().id);
            Ok(())
        })
        .unwrap();
    assert_eq!(remaining, [fixture::capture(1)]);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_cap_7_r_ocr_11_q_fields__a_reopened_draft_retains_choices_and_masked_sources() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
    let mut sheet = corrected_sheet().unwrap();
    let good = fixture::IRON;
    let card = sheet.review().observations()[0].cards()[1].source();
    assert!(sheet.choose_stock(good, card));
    assert!(sheet.correct_price(good, Some("2700.5".parse().unwrap())));
    let draft = sheet.draft_evidence().unwrap();
    let staged = draft.stage(&mut copies).unwrap();
    let mut store = database(path).unwrap();
    admit(&mut store, path, 1, fixture::NOW).unwrap();
    let id = store.create_ocr(&staged, &copies, fixture::NOW).unwrap();
    assert!(store.load_draft(id).unwrap().is_none());
    assert!(store.drafts().unwrap().is_empty());
    drop(store);
    let mut store = SqliteReferenceCache::open(path.join("test.db")).unwrap();
    let events = store.pending_events().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind(), OutboxKind::ReportDraftCreated);
    assert_eq!(events[0].id().aggregate_id(), id.0);
    assert_eq!(events[0].id().version(), 0);
    store.mark_delivered(events[0]).unwrap();
    assert!(store.pending_events().unwrap().is_empty());
    let opened = store.open_ocr(id).unwrap().unwrap();
    assert_eq!(opened.id, id);
    assert_eq!(opened.key, sheet.key());
    assert_eq!(opened.observed_at, draft.observed_at());
    assert_eq!(opened.findings.catalogue, *draft.review().catalogue());
    assert_eq!(opened.findings.scroll, *draft.review().scroll());
    assert_eq!(opened.pages.len(), 2);
    for (page, (original, digest)) in opened.pages.iter().zip(staged.pages()) {
        let capture = original.source().capture();
        assert_eq!(page.image.origin().id, capture);
        assert_eq!(page.image.origin().time, original.source().time());
        assert_eq!(page.digest, digest);
        assert!(matches!(
            &page.version,
            tallyline_workflows::api::model::OcrVersion::Certain(label) if label == "4.9"
        ));
        let pair = copies
            .load_pair(capture, page.digest, &page.geometry)
            .unwrap();
        assert_eq!(&pair.shop, original.panels().shop().raster());
        assert_eq!(&pair.location, original.panels().location().raster());
        assert_eq!(page.cards.len(), original.cards().count());
        for (card, (index, row, choice)) in page.cards.iter().zip(original.cards()) {
            assert_eq!(card.index, index);
            assert_eq!(&card.row, row);
            assert_eq!(card.choice, choice);
            assert_eq!(Some(&card.numbers), original.numbers(index));
        }
    }
    let choice = &opened.choices[&good];
    let expected = &sheet.review().observations()[0];
    assert_eq!(choice.sources.len(), expected.cards().len());
    for (saved, original) in choice.sources.iter().zip(expected.cards()) {
        assert_eq!(saved.capture, original.source().capture());
        assert_eq!(saved.card, original.source().card_index());
    }
    let price = choice.price.unwrap();
    assert_eq!(price.value, "2700.5".parse().unwrap());
    assert_eq!(price.source, None);
    let stock = choice.stock.unwrap();
    assert_eq!(stock.value, "0".parse().unwrap());
    let source = stock.source.unwrap();
    assert_eq!(source.capture, card.capture());
    assert_eq!(source.card, card.card_index());
    assert!(matches!(
        store.create_ocr(&staged, &copies, fixture::NOW),
        Err(OcrDraftError::Conflict)
    ));
    assert_eq!(store.ocr_drafts().unwrap(), [id]);
    store
        .restore_captures(|_| panic!("already consumed"))
        .unwrap();
}

#[test]
fn a_confirmed_file_time_survives_queue_restore_and_report_reopen() {
    use tallyline_capture::api::model::{
        CaptureTime, CaptureTimeSettings, CaptureTimeSource, FileArrival,
    };
    use tallyline_workflows::api::model::OcrVersion;

    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
    let mut store = database(path).unwrap();
    let shown = Timestamp::from_seconds(1_001);
    let time = CaptureTime::from_resolution(
        None,
        shown,
        FileArrival::Imported,
        CaptureTimeSettings::default(),
    );
    let pending = crate::comparison::timed_image(1, time);
    register_image(&mut store, path, 1, pending).unwrap();
    store
        .confirm_capture_time(pending, fixture::NOW, shown)
        .unwrap();
    drop(store);

    let mut store = SqliteReferenceCache::open(path.join("test.db")).unwrap();
    let stale = evidence().unwrap();
    let staged = stale.stage(&mut copies).unwrap();
    assert!(matches!(
        store.create_ocr(&staged, &copies, shown),
        Err(OcrDraftError::Conflict)
    ));
    let mut queue = super::queue().unwrap();
    store
        .restore_captures(|capture| {
            queue.admit(capture);
            Ok(())
        })
        .unwrap();
    let sheet = super::queued_sheet(&mut queue, [1, 2]).unwrap();
    let draft = sheet.draft_evidence().unwrap();
    let staged = draft.stage(&mut copies).unwrap();
    let id = store.create_ocr(&staged, &copies, shown).unwrap();
    drop(store);

    let mut store = SqliteReferenceCache::open(path.join("test.db")).unwrap();
    let opened = store.open_ocr(id).unwrap().unwrap();
    assert_eq!(
        opened.observed_at,
        tallyline_game::api::model::CaptureInstant::Certain(fixture::NOW)
    );
    let page = opened
        .pages
        .iter()
        .find(|page| page.image.origin().id == fixture::capture(1))
        .unwrap();
    let saved = page.image.origin().time;
    assert_eq!(saved.timestamp(), fixture::NOW);
    assert_eq!(saved.source(), CaptureTimeSource::User);
    assert!(matches!(&page.version, OcrVersion::Certain(label) if label == "4.9"));
}

#[test]
fn a_missing_or_changed_import_never_consumes_the_other_page() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
    let draft = evidence().unwrap();
    let staged = draft.stage(&mut copies).unwrap();
    let mut store = database(path).unwrap();
    assert_eq!(
        staged.pages().next().unwrap().0.source().capture(),
        fixture::capture(2)
    );
    for expected in [1, 2] {
        assert!(matches!(
            store.create_ocr(&staged, &copies, fixture::NOW),
            Err(OcrDraftError::Conflict)
        ));
        assert!(store.pending_events().unwrap().is_empty());
        assert!(store.ocr_drafts().unwrap().is_empty());
        let mut queued = Vec::new();
        store
            .restore_captures(|capture| {
                queued.push(capture.origin().id);
                Ok(())
            })
            .unwrap();
        assert_eq!(queued.len(), expected);
        if expected == 1 {
            admit(&mut store, path, 1, Timestamp::from_seconds(999)).unwrap();
        }
    }
}

#[test]
fn an_open_report_keeps_its_registrations_after_the_originals_expire() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
    let draft = evidence().unwrap();
    let staged = draft.stage(&mut copies).unwrap();
    let mut store = database(path).unwrap();
    admit(&mut store, path, 1, fixture::NOW).unwrap();
    admit(&mut store, path, 3, fixture::NOW).unwrap();
    let id = store.create_ocr(&staged, &copies, fixture::NOW).unwrap();
    let mut probes = Vec::new();
    let removed = store
        .prune_processed_files(
            Timestamp::from_seconds(40_000_000),
            RegisterRetention::default(),
            || false,
            |entry| {
                probes.push(entry.id);
                OriginalPresence::Missing
            },
        )
        .unwrap();
    assert!(probes.is_empty());
    assert_eq!(removed, 0);
    assert_eq!(store.ocr_drafts().unwrap(), [id]);
    let mut remaining = Vec::new();
    store
        .restore_captures(|capture| {
            remaining.push(capture.origin().id);
            Ok(())
        })
        .unwrap();
    assert_eq!(remaining, [fixture::capture(3)]);
}

#[test]
fn a_cache_entry_without_version_observations_cannot_date_a_draft() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let mut copies = PanelCopies::new(path.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
    let draft = evidence().unwrap();
    let staged = draft.stage(&mut copies).unwrap();
    let mut store = SqliteReferenceCache::open(path.join("test.db")).unwrap();
    store.replace(&versions()).unwrap();
    for seed in [1, 2] {
        admit(&mut store, path, seed, fixture::NOW).unwrap();
    }
    assert!(matches!(
        store.create_ocr(&staged, &copies, fixture::NOW),
        Err(OcrDraftError::Conflict)
    ));
    assert!(store.ocr_drafts().unwrap().is_empty());
    assert!(store.pending_events().unwrap().is_empty());
    store.commit_refresh(&versions()).unwrap();
    store.create_ocr(&staged, &copies, fixture::NOW).unwrap();
}

#[test]
fn losing_a_staged_pair_before_handover_keeps_both_captures_available() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let directory = path.join("panels");
    let mut copies = PanelCopies::new(directory.clone(), 1024, |_| Some(1_000_000)).unwrap();
    let draft = evidence().unwrap();
    let staged = draft.stage(&mut copies).unwrap();
    let mut store = database(path).unwrap();
    admit(&mut store, path, 1, fixture::NOW).unwrap();
    let file = directory
        .read_dir()
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    std::fs::remove_file(file).unwrap();
    assert_eq!(
        store.create_ocr(&staged, &copies, fixture::NOW),
        Err(OcrDraftError::Evidence(
            super::PanelCopyFailure::MissingOrChanged
        ))
    );
    assert!(store.pending_events().unwrap().is_empty());
    assert!(store.ocr_drafts().unwrap().is_empty());
    let restored = draft.stage(&mut copies).unwrap();
    store.create_ocr(&restored, &copies, fixture::NOW).unwrap();
}

#[test]
fn inspecting_a_saved_page_rechecks_ownership_and_never_recreates_missing_files() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    let directory = path.join("panels");
    let mut copies = PanelCopies::new(directory.clone(), 1024, |_| Some(1_000_000)).unwrap();
    let draft = evidence().unwrap();
    let staged = draft.stage(&mut copies).unwrap();
    let mut store = database(path).unwrap();
    admit(&mut store, path, 1, fixture::NOW).unwrap();
    let id = store.create_ocr(&staged, &copies, fixture::NOW).unwrap();
    let opened = store.open_ocr(id).unwrap().unwrap();
    let key = OcrPanelKey::new(id, &opened.pages[0]);
    let other = OcrPanelKey::new(id, &opened.pages[1]);
    for mismatch in [
        OcrPanelKey {
            digest: other.digest,
            ..key
        },
        OcrPanelKey {
            capture: fixture::capture(7),
            ..key
        },
        OcrPanelKey {
            report: tallyline_reporting::api::model::ReportId(id.0 + 1),
            ..key
        },
    ] {
        assert!(matches!(
            store.open_ocr_page(mismatch),
            Err(OcrDraftError::Invalid)
        ));
    }
    let page = store.open_ocr_page(key).unwrap();
    let pair = files::read_ocr_panels(path, &page).unwrap();
    assert_eq!(&pair.shop, draft.pages()[0].panels().shop().raster());
    assert_eq!(
        &pair.location,
        draft.pages()[0].panels().location().raster()
    );
    std::fs::rename(&directory, path.join("offline")).unwrap();
    assert!(files::read_ocr_panels(path, &page).is_err());
    assert!(!directory.exists());
    assert!(store.open_ocr(id).unwrap().is_some());
}
