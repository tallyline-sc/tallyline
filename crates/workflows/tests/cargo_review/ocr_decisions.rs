// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit OCR review decisions across concurrent readers and restarts.

use super::At;
use super::integrity::with_stored;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_shared_kernel::api::model::{AgeValidity, ObservationAgeSettings, Timestamp};
use tallyline_workflows::api::OcrDraftStore;
use tallyline_workflows::api::model::{OcrDecision, OcrDraftError};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_val_6__age_confirmation_survives_restart_but_never_renews_from_a_stale_view() {
    with_stored(|path, store, id| {
        let initial = store.open_ocr(id).unwrap().unwrap();
        let settings = ObservationAgeSettings::baseline();
        let at = Timestamp::from_seconds(4_601);
        let confirm = OcrDecision::ConfirmAge(settings);
        assert_eq!(
            initial.observation_age(settings, at),
            AgeValidity::Unconfirmed
        );
        let saved = store
            .apply_ocr_decision(&initial, confirm, &At(at))
            .unwrap();
        assert_eq!(saved.observation_age(settings, at), AgeValidity::Confirmed);
        let mut other = SqliteReferenceCache::open(path.join("test.db")).unwrap();
        let reopened = other.open_ocr(id).unwrap().unwrap();
        let expires = Timestamp::from_seconds(8_201);
        let expired = Timestamp::from_seconds(8_202);
        assert_eq!(
            reopened.observation_age(settings, expires),
            AgeValidity::Confirmed
        );
        assert_eq!(
            reopened.observation_age(settings, expired),
            AgeValidity::Unconfirmed
        );
        assert!(matches!(
            other.apply_ocr_decision(&initial, confirm, &At(expired)),
            Err(OcrDraftError::Conflict)
        ));
        let late = Timestamp::from_seconds(87_401);
        assert_eq!(
            reopened.observation_age(settings, late),
            AgeValidity::TooOld
        );
        assert!(matches!(
            other.apply_ocr_decision(&reopened, confirm, &At(late)),
            Err(OcrDraftError::Invalid)
        ));
        assert!(matches!(
            other.apply_ocr_decision(
                &reopened,
                OcrDecision::RecordExpired(Timestamp::from_seconds(999)),
                &At(late)
            ),
            Err(OcrDraftError::Invalid)
        ));
        let current = store.open_ocr(id).unwrap().unwrap();
        assert_eq!(
            current.observation_age(settings, expired),
            AgeValidity::Unconfirmed
        );
    })
    .unwrap();
}

#[test]
fn an_earlier_observation_rechecks_the_patch_and_clears_the_age_decision() {
    with_stored(|path, store, id| {
        let initial = store.open_ocr(id).unwrap().unwrap();
        let settings = ObservationAgeSettings::baseline();
        let at = Timestamp::from_seconds(4_601);
        let confirmed = store
            .apply_ocr_decision(&initial, OcrDecision::ConfirmAge(settings), &At(at))
            .unwrap();
        let earlier = Timestamp::from_seconds(999);
        store
            .apply_ocr_decision(&confirmed, OcrDecision::ObserveEarlier(earlier), &At(at))
            .unwrap();
        let mut other = SqliteReferenceCache::open(path.join("test.db")).unwrap();
        let saved = other.open_ocr(id).unwrap().unwrap();
        assert_eq!(saved.observed_at, initial.observed_at);
        assert_eq!(saved.observation_time(), earlier);
        assert_eq!(
            saved.observation_age(settings, at),
            AgeValidity::Unconfirmed
        );
        assert_eq!(saved.review.age, None);
        assert_eq!(
            saved.review.earlier.as_ref().unwrap().version,
            tallyline_workflows::api::model::OcrVersion::Uncertain("4.9".to_owned(), None)
        );
        assert_eq!(saved.pages[0].version, initial.pages[0].version);
        for time in [earlier, initial.observation_time(), at] {
            assert!(matches!(
                other.apply_ocr_decision(&saved, OcrDecision::ObserveEarlier(time), &At(at)),
                Err(OcrDraftError::Invalid)
            ));
        }
    })
    .unwrap();
}

#[test]
fn crossing_the_hard_limit_while_editing_requires_a_new_explicit_choice() {
    with_stored(|path, store, id| {
        let initial = store.open_ocr(id).unwrap().unwrap();
        let earlier = Timestamp::from_seconds(999);
        let at = Timestamp::from_millis(87_399_001);
        assert!(matches!(
            store.apply_ocr_decision(&initial, OcrDecision::ObserveEarlier(earlier), &At(at)),
            Err(OcrDraftError::Invalid)
        ));
        let saved = store
            .apply_ocr_decision(&initial, OcrDecision::RecordExpired(earlier), &At(at))
            .unwrap();
        assert_eq!(saved.observation_time(), earlier);
        assert_eq!(
            saved.observation_age(ObservationAgeSettings::baseline(), at),
            AgeValidity::TooOld
        );
        let commodity = *saved.choices.keys().next().expect("working row");
        for decision in [
            OcrDecision::CorrectPrice(commodity, Some("123".parse().expect("price"))),
            OcrDecision::CorrectStock(commodity, Some("45".parse().expect("stock"))),
        ] {
            assert!(matches!(
                store.apply_ocr_decision(&saved, decision, &At(at)),
                Err(OcrDraftError::Invalid)
            ));
        }
        let unchanged = store.open_ocr(id).unwrap().unwrap();
        assert_eq!(unchanged.review, saved.review);
        assert_eq!(unchanged.choices, saved.choices);

        let mut other = SqliteReferenceCache::open(path.join("test.db")).unwrap();
        let reopened = other.open_ocr(id).unwrap().unwrap();
        let boundary = Timestamp::from_millis(87_399_000);
        let settings = ObservationAgeSettings::baseline();
        assert_eq!(
            reopened.observation_age(settings, boundary),
            AgeValidity::TooOld
        );
        for decision in [
            OcrDecision::ConfirmAge(settings),
            OcrDecision::CorrectStock(commodity, None),
        ] {
            assert!(matches!(
                other.apply_ocr_decision(&reopened, decision, &At(boundary)),
                Err(OcrDraftError::Invalid)
            ));
        }
    })
    .unwrap();
}

#[test]
fn the_age_check_runs_with_the_write_reservation_held() {
    struct DuringWrite(rusqlite::Connection);

    impl tallyline_shared_kernel::api::Clock for DuringWrite {
        fn now(&self) -> Timestamp {
            let error = self
                .0
                .execute_batch("BEGIN IMMEDIATE")
                .expect_err("writer owns the reservation");
            assert_eq!(
                error.sqlite_error_code(),
                Some(rusqlite::ErrorCode::DatabaseBusy)
            );
            Timestamp::from_millis(87_399_001)
        }
    }

    with_stored(|path, store, id| {
        let latest = store.open_ocr(id).unwrap().unwrap();
        let other = rusqlite::Connection::open(path.join("test.db")).unwrap();
        other.busy_timeout(std::time::Duration::ZERO).unwrap();
        let earlier = Timestamp::from_seconds(999);
        let clock = DuringWrite(other);
        assert!(matches!(
            store.apply_ocr_decision(&latest, OcrDecision::ObserveEarlier(earlier), &clock),
            Err(OcrDraftError::Invalid)
        ));
        assert_eq!(store.open_ocr(id).unwrap().unwrap().review, latest.review);
        let saved = store
            .apply_ocr_decision(&latest, OcrDecision::RecordExpired(earlier), &clock)
            .unwrap();
        assert_eq!(saved.observation_time(), earlier);
    })
    .unwrap();
}
