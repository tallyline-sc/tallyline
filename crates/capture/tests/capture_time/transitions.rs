// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Berlin local time transitions in 2026.

use super::Berlin;
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSettings, CaptureTimeSource, FileArrival, LocalResolution,
};
use tallyline_game::api::model::CaptureInstant;
use tallyline_shared_kernel::api::model::{CivilTime, Timestamp};

const SPRING: Option<CivilTime> = CivilTime::new(2026, 3, 29, 2, 30, 0);

#[test]
fn r_cap_5_q_policy__a_spring_gap_never_borrows_a_live_watchers_certainty() {
    let modified = Timestamp::from_seconds(1_774_747_800);
    let time = CaptureTime::from_file(
        SPRING,
        modified,
        FileArrival::Watched {
            first_seen: modified,
        },
        &Berlin,
        CaptureTimeSettings::default(),
    );
    assert_eq!(time.source(), CaptureTimeSource::FileMtime);
    assert_eq!(time.instant(), CaptureInstant::Uncertain(modified));
}

const AUTUMN: Option<CivilTime> = CivilTime::new(2026, 10, 25, 2, 30, 0);

#[test]
fn r_cap_5_q_policy__an_overlap_picks_the_nearest_in_range_or_the_earlier_instant() {
    let early = 1_792_888_200_000;
    let late = early + 3_600_000;
    for (modified, chosen) in [
        (early, early),
        (late, late),
        (late - 120_000, late),
        (late + 120_000, late),
        (late - 120_001, early),
        (late + 120_001, early),
        (early + 1_800_000, early),
    ] {
        let time = CaptureTime::from_file(
            AUTUMN,
            Timestamp::from_millis(modified),
            FileArrival::Imported,
            &Berlin,
            CaptureTimeSettings::default(),
        );
        assert_eq!(time.source(), CaptureTimeSource::FileName);
        assert_eq!(
            time.instant(),
            CaptureInstant::Uncertain(Timestamp::from_millis(chosen)),
            "mtime {modified}"
        );
    }
}

#[test]
fn r_cap_5_q_policy__missing_zone_rules_and_impossible_overlaps_cannot_produce_a_certain_time() {
    struct MissingZone;
    impl LocalTimeZone for MissingZone {
        fn resolve(&self, _: CivilTime) -> LocalResolution {
            LocalResolution::Unavailable
        }
    }

    let modified = Timestamp::from_seconds(1_792_888_079);
    let arrival = FileArrival::Watched {
        first_seen: modified,
    };
    let settings = CaptureTimeSettings::default();
    for time in [
        CaptureTime::from_file(AUTUMN, modified, arrival, &MissingZone, settings),
        CaptureTime::from_file(AUTUMN, modified, arrival, &Berlin, settings),
    ] {
        assert_eq!(time.source(), CaptureTimeSource::FileMtime);
        assert_eq!(time.instant(), CaptureInstant::Uncertain(modified));
    }
}
