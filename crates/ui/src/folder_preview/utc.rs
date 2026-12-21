// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! UTC calendar input for folder cutoffs and observation times.

use crate::catalogue::Message;
use tallyline_shared_kernel::api::model::{CivilTime, Timestamp};

pub(super) const DATE_TIME_LENGTH: usize = "YYYY-MM-DD HH:MM:SS".len();

pub(super) fn parse(text: &str) -> Result<Option<Timestamp>, Message> {
    if text.is_empty() {
        return Ok(None);
    }
    calendar_second(text)
        .map(|second| Some(second.as_utc()))
        .ok_or(Message::SettingsFolderDateError)
}

pub(crate) fn calendar_second(text: &str) -> Option<CivilTime> {
    if text.len() != DATE_TIME_LENGTH {
        return None;
    }
    let (date, time) = text.split_once(' ')?;
    let (year, month, day) = if let Some((year, rest)) = date.split_once('-') {
        let (month, day) = rest.split_once('-')?;
        (year, month, day)
    } else {
        let (day, rest) = date.split_once('.')?;
        let (month, year) = rest.split_once('.')?;
        (year, month, day)
    };
    let (hour, rest) = time.split_once(':')?;
    let (minute, second) = rest.split_once(':')?;
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    CivilTime::new(
        year.parse().ok()?,
        pair(month)?,
        pair(day)?,
        pair(hour)?,
        pair(minute)?,
        pair(second)?,
    )
}

fn pair(text: &str) -> Option<u8> {
    if text.len() != 2 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}
