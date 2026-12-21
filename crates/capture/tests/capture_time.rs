// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Capture dates through the public ingestion policy.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

#[path = "capture_time/cutoff.rs"]
mod cutoff;
#[path = "capture_time/transitions.rs"]
mod transitions;

use std::time::Duration;
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSettings, CaptureTimeSource, FileArrival, InvalidCaptureTimeSettings,
    LocalResolution,
};
use tallyline_game::api::model::CaptureInstant;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{CivilTime, Timestamp};

const ORBITUARY: Option<CivilTime> = CivilTime::new(2026, 11, 2, 17, 14, 50);
const CAPTURED: Timestamp = Timestamp::from_seconds(1_793_636_090);

struct Berlin;

impl LocalTimeZone for Berlin {
    fn resolve(&self, local: CivilTime) -> LocalResolution {
        if Some(local) == CivilTime::new(2026, 3, 29, 2, 30, 0) {
            return LocalResolution::Gap;
        }
        if Some(local) == CivilTime::new(2026, 10, 25, 2, 30, 0) {
            return LocalResolution::Overlap {
                first: Timestamp::from_seconds(1_792_891_800),
                second: Timestamp::from_seconds(1_792_888_200),
            };
        }
        assert_eq!(Some(local), ORBITUARY, "Unexpected local capture time.");
        LocalResolution::Unique(CAPTURED)
    }
}

#[test]
fn r_cap_5_q_policy__stored_times_preserve_only_possible_source_and_certainty_pairs() {
    let at = Timestamp::from_millis(12_345);
    let certain = CaptureInstant::Certain(at);
    let uncertain = CaptureInstant::Uncertain(at);
    for (source, instant) in [
        (CaptureTimeSource::FileName, certain),
        (CaptureTimeSource::FileName, uncertain),
        (CaptureTimeSource::FileMtime, certain),
        (CaptureTimeSource::FileMtime, uncertain),
        (CaptureTimeSource::ClipboardEvent, certain),
        (CaptureTimeSource::PasteTime, uncertain),
        (CaptureTimeSource::User, certain),
    ] {
        let time = CaptureTime::reconstitute(source, instant).expect("valid capture time");
        assert_eq!(time.source(), source);
        assert_eq!(time.instant(), instant);
    }
    for (source, instant) in [
        (CaptureTimeSource::ClipboardEvent, uncertain),
        (CaptureTimeSource::PasteTime, certain),
        (CaptureTimeSource::User, uncertain),
    ] {
        assert_eq!(
            CaptureTime::reconstitute(source, instant),
            None,
            "{source:?}"
        );
    }
}

#[test]
fn r_cap_5_q_policy__a_copied_star_citizen_file_keeps_its_original_local_second() {
    let time = CaptureTime::from_file(
        ORBITUARY,
        Timestamp::from_seconds(1_800_000_000),
        FileArrival::Imported,
        &Berlin,
        CaptureTimeSettings::default(),
    );
    assert_eq!(time.source(), CaptureTimeSource::FileName);
    assert_eq!(time.instant(), CaptureInstant::Certain(CAPTURED));
}

#[test]
fn r_cap_5_q_policy__calendar_bounds_match_the_utc_log_reader() {
    for (year, month, day, hour, minute, second) in [
        (1969, 12, 31, 23, 59, 59),
        (10000, 1, 1, 0, 0, 0),
        (2000, 0, 1, 0, 0, 0),
        (2000, 13, 1, 0, 0, 0),
        (2000, 1, 0, 0, 0, 0),
        (2000, 1, 32, 0, 0, 0),
        (2000, 2, 30, 0, 0, 0),
        (2000, 2, 29, 0, 60, 0),
    ] {
        assert!(CivilTime::new(year, month, day, hour, minute, second).is_none());
    }
    for (civil, seconds) in [
        (CivilTime::new(1970, 1, 1, 0, 0, 0), 0),
        (CivilTime::new(2000, 3, 1, 0, 0, 0), 951_868_800),
        (CivilTime::new(9999, 12, 31, 23, 59, 59), 253_402_300_799),
    ] {
        assert_eq!(
            civil.map(CivilTime::as_utc),
            Some(Timestamp::from_seconds(seconds))
        );
    }
    let leap = CivilTime::new(2000, 2, 29, 23, 59, 59);
    assert_eq!(
        leap.map(CivilTime::as_utc),
        Some(Timestamp::from_seconds(951_868_799)),
        "UTC logs and local names must use the same calendar."
    );
}

#[test]
fn r_cap_5_q_policy__file_age_is_reliable_only_near_a_live_sighting() {
    let modified = Timestamp::from_millis(150_000);
    for (first_seen, expected) in [
        (30_000, CaptureInstant::Certain(modified)),
        (270_000, CaptureInstant::Certain(modified)),
        (29_999, CaptureInstant::Uncertain(modified)),
        (270_001, CaptureInstant::Uncertain(modified)),
    ] {
        let arrival = FileArrival::Watched {
            first_seen: Timestamp::from_millis(first_seen),
        };
        let time = CaptureTime::from_file(
            None,
            modified,
            arrival,
            &Berlin,
            CaptureTimeSettings::default(),
        );
        assert_eq!(time.source(), CaptureTimeSource::FileMtime);
        assert_eq!(time.instant(), expected, "sighting {first_seen}");
    }
}

#[test]
fn r_cap_5_q_policy__a_future_filename_outside_tolerance_overrides_live_certainty() {
    for (delta, source) in [
        (120_000, CaptureTimeSource::FileName),
        (120_001, CaptureTimeSource::FileMtime),
    ] {
        let modified = Timestamp::from_millis(CAPTURED.seconds() * 1_000 - delta);
        let time = CaptureTime::from_file(
            ORBITUARY,
            modified,
            FileArrival::Watched {
                first_seen: modified,
            },
            &Berlin,
            CaptureTimeSettings::default(),
        );
        assert_eq!(time.source(), source, "difference {delta}");
        let expected = if source == CaptureTimeSource::FileName {
            CaptureInstant::Certain(CAPTURED)
        } else {
            CaptureInstant::Uncertain(modified)
        };
        assert_eq!(time.instant(), expected, "difference {delta}");
    }
}

#[test]
fn r_cap_5_q_policy__named_and_live_tolerances_can_be_tightened_independently()
-> Result<(), InvalidCaptureTimeSettings> {
    let second = Duration::from_secs(1);
    let modified = Timestamp::from_seconds(CAPTURED.seconds() - 1);
    let arrival = FileArrival::Watched {
        first_seen: CAPTURED,
    };
    for (name_limit, live_limit, named, live) in [
        (
            second,
            Duration::ZERO,
            CaptureInstant::Certain(CAPTURED),
            CaptureInstant::Uncertain(modified),
        ),
        (
            Duration::ZERO,
            second,
            CaptureInstant::Uncertain(modified),
            CaptureInstant::Certain(modified),
        ),
    ] {
        let settings = CaptureTimeSettings::new(name_limit, live_limit)?;
        let resolve =
            |name| CaptureTime::from_file(name, modified, arrival, &Berlin, settings).instant();
        assert_eq!(resolve(ORBITUARY), named);
        assert_eq!(resolve(None), live);
    }
    for invalid in [
        Duration::from_millis(120_001),
        Duration::from_nanos(1),
        Duration::MAX,
    ] {
        assert_eq!(
            CaptureTimeSettings::new(invalid, second),
            Err(InvalidCaptureTimeSettings::FileName)
        );
        assert_eq!(
            CaptureTimeSettings::new(second, invalid),
            Err(InvalidCaptureTimeSettings::LiveSighting)
        );
    }
    Ok(())
}

struct FixedClock(Timestamp);

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

#[test]
fn r_cap_5_q_policy__only_a_live_clipboard_event_dates_image_data_with_certainty() {
    let clock = FixedClock(Timestamp::from_seconds(u64::MAX));
    let event = CaptureTime::clipboard_event(&clock);
    assert_eq!(event.source(), CaptureTimeSource::ClipboardEvent);
    assert_eq!(event.instant(), CaptureInstant::Certain(clock.now()));
    let paste = CaptureTime::paste(&clock);
    assert_eq!(paste.source(), CaptureTimeSource::PasteTime);
    assert_eq!(paste.instant(), CaptureInstant::Uncertain(clock.now()));
}

#[test]
fn r_cap_5_q_policy__confirmation_preserves_or_lowers_the_shown_time() -> Result<(), &'static str> {
    let shown = CaptureTime::paste(&FixedClock(CAPTURED));
    let earlier = Timestamp::from_seconds(CAPTURED.seconds() - 1);
    for accepted in [CAPTURED, earlier] {
        let confirmed = shown.confirm(accepted).ok_or("time was not later")?;
        assert_eq!(confirmed.source(), CaptureTimeSource::User);
        assert_eq!(confirmed.instant(), CaptureInstant::Certain(accepted));
        assert!(
            confirmed
                .confirm(Timestamp::from_seconds(accepted.seconds() + 1))
                .is_none()
        );
    }
    assert!(shown.confirm(Timestamp::from_seconds(u64::MAX)).is_none());
    Ok(())
}

#[test]
fn r_cap_5_q_policy__an_unnamed_import_needs_confirmation_even_when_its_time_matches_now() {
    let modified = FixedClock(CAPTURED).now();
    for (arrival, expected) in [
        (FileArrival::Imported, CaptureInstant::Uncertain(modified)),
        (
            FileArrival::Watched {
                first_seen: modified,
            },
            CaptureInstant::Certain(modified),
        ),
    ] {
        let time = CaptureTime::from_file(
            None,
            modified,
            arrival,
            &Berlin,
            CaptureTimeSettings::default(),
        );
        assert_eq!(time.source(), CaptureTimeSource::FileMtime);
        assert_eq!(time.instant(), expected, "arrival {arrival:?}");
    }
}
