// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Star Citizen screenshot names with an opaque three-digit hexadecimal suffix.

use std::str::FromStr;
use tallyline_shared_kernel::api::model::CivilTime;

const NAME_BYTES: usize = "ScreenShot-YYYY-MM-DD_HH-MM-SS-HEX.jpg".len();

/// Returns local time only for a complete, verified Star Citizen screenshot basename.
#[must_use]
pub fn screenshot_local_time(name: &str) -> Option<CivilTime> {
    if name.len() != NAME_BYTES {
        return None;
    }
    let body = name.strip_prefix("ScreenShot-")?.strip_suffix(".jpg")?;
    let (date, time) = body.split_once('_')?;
    let (time, suffix) = time.rsplit_once('-')?;
    if suffix.len() != 3
        || !suffix
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F'))
    {
        return None;
    }
    let (year, rest) = date.split_once('-')?;
    let (month, day) = rest.split_once('-')?;
    let (hour, rest) = time.split_once('-')?;
    let (minute, second) = rest.split_once('-')?;
    CivilTime::new(
        digits(year, 4)?,
        digits(month, 2)?,
        digits(day, 2)?,
        digits(hour, 2)?,
        digits(minute, 2)?,
        digits(second, 2)?,
    )
}

fn digits<T: FromStr>(text: &str, width: usize) -> Option<T> {
    if text.len() != width || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}
