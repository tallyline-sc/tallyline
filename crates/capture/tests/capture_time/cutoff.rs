// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! The folder cutoff is fixed at creation and uses the attributed time.

use tallyline_capture::api::model::{CaptureTime, CaptureTimeSettings, FileArrival, ImportCutoff};
use tallyline_shared_kernel::api::model::Timestamp;

use super::{Berlin, CAPTURED, FixedClock, ORBITUARY};

#[test]
fn the_default_excludes_the_exact_hard_limit_and_keeps_the_next_millisecond() {
    let clock = FixedClock(Timestamp::from_millis(86_403_600));
    let Some(cutoff) = ImportCutoff::for_new_folder(&clock) else {
        panic!("valid cutoff");
    };
    for (millis, allowed) in [(3599, false), (3600, false), (3601, true)] {
        let time = CaptureTime::from_file(
            None,
            Timestamp::from_millis(millis),
            FileArrival::Imported,
            &Berlin,
            CaptureTimeSettings::default(),
        );
        assert_eq!(cutoff.admits(time), allowed);
    }
}

#[test]
fn the_cutoff_uses_the_original_name_time_and_can_be_lifted_explicitly() {
    let later = Timestamp::from_seconds(1_800_000_000);
    for arrival in [
        FileArrival::Imported,
        FileArrival::Watched { first_seen: later },
    ] {
        let copy = CaptureTime::from_file(
            ORBITUARY,
            later,
            arrival,
            &Berlin,
            CaptureTimeSettings::default(),
        );
        assert!(!ImportCutoff::newer_than(CAPTURED).admits(copy));
        assert!(ImportCutoff::newer_than(Timestamp::from_seconds(1_793_636_089)).admits(copy));
        assert!(ImportCutoff::include_older().admits(copy));
    }
}

#[test]
fn an_invalid_clock_cannot_implicitly_disable_the_cutoff() {
    assert_eq!(
        ImportCutoff::for_new_folder(&FixedClock(Timestamp::from_millis(86_399_999))),
        None
    );
    assert_eq!(
        ImportCutoff::for_new_folder(&FixedClock(Timestamp::from_seconds(86_400))),
        Some(ImportCutoff::newer_than(Timestamp::from_seconds(0)))
    );
    let last = Timestamp::from_seconds(u64::MAX);
    assert_eq!(
        ImportCutoff::for_new_folder(&FixedClock(last)),
        Some(ImportCutoff::newer_than(Timestamp::from_seconds(
            u64::MAX - 86_400
        )))
    );
}

#[test]
fn the_preview_preserves_uncertain_evidence_and_resets_for_an_explicit_opt_in() {
    let candidate = |seconds| {
        CaptureTime::from_file(
            None,
            Timestamp::from_seconds(seconds),
            FileArrival::Imported,
            &Berlin,
            CaptureTimeSettings::default(),
        )
    };
    let initial = ImportCutoff::newer_than(Timestamp::from_seconds(10)).preview();
    let mut limited = initial;
    assert_eq!(limited.oldest_skipped(), None);
    let mut all = ImportCutoff::include_older().preview();
    for seconds in [10, 4, 9, 11, 12, 4] {
        limited = limited.observe(candidate(seconds));
        all = all.observe(candidate(seconds));
    }
    assert_eq!(initial.eligible(), 0);
    assert_eq!(initial.skipped(), 0);
    assert_eq!(limited.eligible(), 2);
    assert_eq!(limited.skipped(), 4);
    assert_eq!(limited.oldest_skipped(), Some(candidate(4).instant()));
    assert_eq!(all.eligible(), 6);
    assert_eq!(all.skipped(), 0);
    assert_eq!(all.oldest_skipped(), None);
}

#[test]
fn the_earliest_instant_stays_uncertain_if_either_tied_candidate_needs_confirmation() {
    let candidate = |name| {
        CaptureTime::from_file(
            name,
            CAPTURED,
            FileArrival::Imported,
            &Berlin,
            CaptureTimeSettings::default(),
        )
    };
    let named = candidate(ORBITUARY);
    let modified = candidate(None);
    for pair in [[named, modified], [modified, named]] {
        let mut preview = ImportCutoff::newer_than(CAPTURED).preview();
        for time in pair {
            preview = preview.observe(time);
        }
        assert_eq!(preview.skipped(), 2);
        assert_eq!(preview.oldest_skipped(), Some(modified.instant()));
    }
}
