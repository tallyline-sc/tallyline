// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gregorian calendar seconds before choosing a time zone.

use crate::api::model::Timestamp;

/// A calendar second between 1970 and 9999 with no offset or leap seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CivilTime {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
}

impl CivilTime {
    /// Returns `None` for invalid dates, unsupported years and out-of-range clock fields.
    #[must_use]
    pub const fn new(
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> Option<Self> {
        if year < 1970
            || year > 9999
            || month == 0
            || month > 12
            || day == 0
            || day > days_in_month(year, month)
            || hour >= 24
            || minute >= 60
            || second >= 60
        {
            return None;
        }
        Some(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }

    /// Interprets these components as UTC, without applying a local offset.
    #[must_use]
    pub fn as_utc(self) -> Timestamp {
        let years = u64::from(self.year - 1970);
        let leap_days = leap_days_before(self.year) - leap_days_before(1970);
        let month_days: u64 = (1..self.month)
            .map(|m| u64::from(days_in_month(self.year, m)))
            .sum();
        let days = years * 365 + leap_days + month_days + u64::from(self.day - 1);
        let hours = days * 24 + u64::from(self.hour);
        let minutes = hours * 60 + u64::from(self.minute);
        Timestamp::from_seconds(minutes * 60 + u64::from(self.second))
    }
}

fn leap_days_before(year: u16) -> u64 {
    let y = u64::from(year - 1);
    y / 4 - y / 100 + y / 400
}

const fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
