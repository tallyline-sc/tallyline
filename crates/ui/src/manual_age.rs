// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Elapsed time in manual entry and review, relative to the stored observation.

use crate::api::Catalogue;

const MINUTE: u128 = 60;
const HOUR: u128 = 60 * MINUTE;
const DAY: u128 = 24 * HOUR;

pub(crate) fn format(seconds: u128, catalogue: &Catalogue) -> String {
    let pluralise = |amount, one, many| (amount, if amount == 1 { one } else { many });
    let (amount, unit) = if seconds >= DAY {
        pluralise(seconds / DAY, "review.day", "review.days")
    } else if seconds >= HOUR {
        pluralise(seconds / HOUR, "review.hour", "review.hours")
    } else if seconds >= 2 * MINUTE {
        (seconds / MINUTE, "review.minutes")
    } else {
        pluralise(seconds, "review.second", "reference.seconds")
    };
    format!("{amount} {}", catalogue.text(unit))
}

#[cfg(test)]
mod tests {
    use super::{Catalogue, DAY, HOUR, MINUTE};

    #[test]
    fn manual_age_keeps_short_intervals_exact_and_pluralises_whole_units() {
        let catalogue = Catalogue::english().expect("English messages");
        for (elapsed, label) in [
            (0, "0 seconds"),
            (1, "1 second"),
            (100, "100 seconds"),
            (2 * MINUTE, "2 minutes"),
            (HOUR, "1 hour"),
            (DAY - 1, "23 hours"),
            (DAY, "1 day"),
            (2 * DAY, "2 days"),
        ] {
            assert_eq!(super::format(elapsed, &catalogue), label);
        }
    }
}
