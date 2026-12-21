// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Upgrade of a local OCR Draft with typed amounts and a bound source page.

use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::path::Path;
use tallyline_adapter_storage::api::{DatabaseBackup, SqliteReferenceCache};
use tallyline_shared_kernel::api::model::{CaptureId, CommodityId, ReportId};

fn populate(path: &Path) {
    drop(SqliteReferenceCache::open(path).expect("create the shared table layout"));
    let connection = Connection::open(path).expect("open fixture");
    connection
        .execute_batch(include_str!("../fixtures/schema-twenty-one-draft.sql"))
        .expect("install the schema 21 draft");
    let original: &[u8] = if cfg!(windows) {
        b"WC\0:\0\\\0a\0.\0p\0n\0g\0"
    } else {
        b"U/a.png"
    };
    connection
        .execute(
            "INSERT INTO processed_files
             SELECT capture_sha256,?1,100,1,0,1100,'imported',NULL FROM ocr_pages",
            [original],
        )
        .expect("register the imported image");
}

fn draft_records(path: &Path) -> rusqlite::Result<Vec<Vec<Value>>> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut statement = connection.prepare(
        "SELECT r.id,r.version,r.payload,r.phase,r.kind,r.ocr_sha256,recent.changed_order,
                p.ordinal,p.capture_sha256,p.pair_sha256,p.source_payload
         FROM reports r LEFT JOIN report_recents recent ON recent.report_id=r.id
         LEFT JOIN ocr_pages p ON p.report_id=r.id ORDER BY r.id,p.ordinal",
    )?;
    let columns = statement.column_count();
    let records = statement.query_map([], |row| {
        (0..columns).map(|column| row.get(column)).collect()
    })?;
    records.collect()
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_nf_11_r_cap_7__twenty_one_requires_backup_and_keeps_saved_ocr_choices() {
    check_upgrade(21);
}

#[test]
fn a_reviewed_draft_keeps_its_choice_and_price_confirmation_after_backup() {
    check_upgrade(22);
}

#[test]
fn an_earlier_observation_retains_its_time_and_version_after_backup() {
    check_upgrade(23);
}

#[test]
fn schema_24_preserves_an_explicit_zero_and_its_independent_price_decision() {
    check_upgrade(24);
}

#[test]
fn schema_27_preserves_the_original_version_evidence_without_creating_consent() {
    check_upgrade(27);
}

#[test]
fn schema_26_keeps_status_unset_and_preserves_existing_decisions() {
    check_upgrade(26);
}

#[test]
fn schema_25_keeps_sizes_optional_until_a_card_is_chosen() {
    check_upgrade(25);
}

fn check_upgrade(version: u32) {
    use tallyline_workflows::api::OcrDraftStore;
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tallyline-schema-{version}-{}", std::process::id()));
    fs::create_dir(&root).expect("isolated directory");
    let path = root.join("application.db");
    let backup = root.join("backup.db");
    populate(&path);
    if matches!(version, 22 | 24..=27) {
        Connection::open(&path)
            .expect("open fixture")
            .execute_batch(include_str!("../fixtures/schema-twenty-two-review.sql"))
            .expect("install the price confirmation");
    } else if version == 23 {
        Connection::open(&path)
            .expect("open fixture")
            .execute_batch(include_str!("../fixtures/schema-twenty-three-earlier.sql"))
            .expect("install the earlier observation");
    }
    if version >= 24 {
        Connection::open(&path)
            .expect("open fixture")
            .pragma_update(None, "user_version", version)
            .expect("mark the saved price decision with the fixture schema");
    }
    super::assert_backup_required(&path);
    drop(super::upgrade(&path, &backup, version).expect("upgrade after verified backup"));
    super::assert_backup_metadata(&backup, version);
    let schema: u32 = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .expect("read the upgraded database")
        .pragma_query_one(None, "user_version")
        .expect("upgraded schema");
    assert_eq!(schema, 28);
    DatabaseBackup::open(&backup).expect("verify the schema and source bindings");
    assert_eq!(
        draft_records(&path).expect("upgraded draft"),
        draft_records(&backup).expect("original draft"),
        "the format marker must preserve the revision, selections and source bytes"
    );
    let mut store = SqliteReferenceCache::open(&path).expect("reopen the upgraded database");
    let id = ReportId(1);
    assert_eq!(store.ocr_drafts().expect("list saved drafts"), [id]);
    let draft = store.open_ocr(id).expect("read draft").expect("draft kept");
    let row = &draft.choices[&CommodityId(42)];
    assert!(draft.review.major_stocks.is_empty());
    assert!(draft.review.version.is_none());
    let price = row.price.expect("typed price");
    assert_eq!(price.value.to_string(), "4293");
    assert_eq!(price.source, None);
    if matches!(version, 22 | 24..=27) {
        assert_eq!(draft.review.revision, 1);
        assert_eq!(draft.review.major_prices[&CommodityId(42)].field, price);
    } else if version == 23 {
        use tallyline_shared_kernel::api::model::{AgeValidity, ObservationAgeSettings, Timestamp};
        use tallyline_workflows::api::model::OcrVersion;

        assert_eq!(draft.review.revision, 1);
        assert!(draft.review.major_prices.is_empty());
        assert_eq!(draft.observation_time(), Timestamp::from_millis(900));
        assert_eq!(
            draft.review.earlier.as_ref().expect("earlier time").version,
            OcrVersion::Certain("4.9".to_owned())
        );
        assert_eq!(
            draft.observation_age(ObservationAgeSettings::baseline(), draft.created_at),
            AgeValidity::Fresh
        );
    } else {
        assert_eq!(draft.review.revision, 0);
        assert!(draft.review.major_prices.is_empty());
    }
    assert_eq!(row.stock.expect("explicit zero").value.to_string(), "0");
    assert_eq!(row.sources[0].capture, CaptureId::from_sha256([42; 32]));
    assert_eq!(row.sources[0].card, 2);
    assert_eq!(row.sizes, None);
    assert_eq!(row.status, None);
    assert!(draft.review.major_statuses.is_empty());
    if version == 25 {
        check_sizes(store, &path, &draft);
    } else {
        drop(store);
    }
    fs::remove_file(backup).expect("remove the test backup");
    fs::remove_file(path).expect("remove the test database");
    fs::remove_dir(root).expect("remove the empty test directory");
}

fn check_sizes(
    mut store: SqliteReferenceCache,
    path: &Path,
    draft: &tallyline_workflows::api::model::OcrDraft,
) {
    use tallyline_shared_kernel::api::Clock;
    use tallyline_shared_kernel::api::model::{ContainerSize, Timestamp};
    use tallyline_workflows::api::OcrDraftStore;
    use tallyline_workflows::api::model::{OcrDecision, OcrDraftError};

    struct Now;
    impl Clock for Now {
        fn now(&self) -> Timestamp {
            Timestamp::from_seconds(2)
        }
    }

    let id = CommodityId(42);
    let row = &draft.choices[&id];
    let source = row.sources[0];
    let choose = OcrDecision::ChooseSizes(id, Some(source));
    let clear = OcrDecision::ChooseSizes(id, None);
    let mut other = source;
    other.card += 1;
    for invalid in [
        clear,
        OcrDecision::ChooseSizes(id, Some(other)),
        OcrDecision::ChooseSizes(CommodityId(43), Some(source)),
    ] {
        assert!(matches!(
            store.apply_ocr_decision(draft, invalid, &Now),
            Err(OcrDraftError::Invalid)
        ));
    }
    let chosen = store
        .apply_ocr_decision(draft, choose, &Now)
        .expect("select sizes");
    assert!(matches!(
        store.apply_ocr_decision(draft, clear, &Now),
        Err(OcrDraftError::Conflict)
    ));
    assert!(matches!(
        store.apply_ocr_decision(&chosen, choose, &Now),
        Err(OcrDraftError::Invalid)
    ));
    drop(store);
    let mut store = SqliteReferenceCache::open(path).expect("reopen");
    let opened = store
        .open_ocr(draft.id)
        .expect("read")
        .expect("saved choice");
    assert_eq!(opened.choices[&id].sizes, Some(source));
    assert_eq!(
        opened.selected_sizes(id),
        Some(ContainerSize::ALL.as_slice())
    );
    assert_eq!(opened.review.major_prices, draft.review.major_prices);
    let cleared = store
        .apply_ocr_decision(&opened, clear, &Now)
        .expect("omit sizes");
    assert_eq!(cleared.choices, draft.choices);
    assert_eq!(cleared.review.major_prices, draft.review.major_prices);
    assert_eq!(cleared.review.revision, draft.review.revision + 2);
}
