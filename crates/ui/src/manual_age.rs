// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Elapsed time in manual entry and review, relative to the stored observation.

use crate::api::Catalogue;
use crate::catalogue::Message;

const MINUTE: u128 = 60;
const HOUR: u128 = 60 * MINUTE;
const DAY: u128 = 24 * HOUR;

pub(crate) fn format(seconds: u128, catalogue: &Catalogue) -> String {
    if seconds >= DAY {
        catalogue.elapsed(seconds / DAY, "day")
    } else if seconds >= HOUR {
        catalogue.elapsed(seconds / HOUR, "hour")
    } else if seconds >= 2 * MINUTE {
        catalogue.elapsed(seconds / MINUTE, "minute")
    } else {
        self::seconds(seconds, catalogue)
    }
}

pub(crate) fn seconds(amount: u128, catalogue: &Catalogue) -> String {
    catalogue.elapsed(amount, "second")
}

pub(crate) fn reference(age: Option<u128>, catalogue: &Catalogue) -> String {
    age.map_or_else(
        || catalogue.label(Message::ReferenceAgeUnknown).to_owned(),
        |seconds| {
            format!(
                "{} {}",
                catalogue.label(Message::ReferenceAge),
                format(seconds, catalogue)
            )
        },
    )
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
