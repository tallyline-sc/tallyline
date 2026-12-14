// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validated UTC game-log timestamps.

use std::ops::Range;
use std::str::FromStr;
use std::time::Duration;
use tallyline_shared_kernel::api::model::{CivilTime, Timestamp};

pub(crate) fn parse(text: &str) -> Option<Timestamp> {
    let value = text.strip_prefix('<')?.split_once('>')?.0;
    if value.len() != 24
        || value.get(4..5)? != "-"
        || value.get(7..8)? != "-"
        || value.get(10..11)? != "T"
        || value.get(13..14)? != ":"
        || value.get(16..17)? != ":"
        || value.get(19..20)? != "."
        || value.get(23..24)? != "Z"
    {
        return None;
    }
    let second = CivilTime::new(
        number(value, 0..4)?,
        number(value, 5..7)?,
        number(value, 8..10)?,
        number(value, 11..13)?,
        number(value, 14..16)?,
        number(value, 17..19)?,
    )?;
    second
        .as_utc()
        .checked_add(Duration::from_millis(number(value, 20..23)?))
}

fn number<T: FromStr>(text: &str, range: Range<usize>) -> Option<T> {
    let digits = text.get(range)?;
    if !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}
