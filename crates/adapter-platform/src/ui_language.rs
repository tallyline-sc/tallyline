// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selection of the first supported interface language from local preferences.

use tallyline_workflows::api::model::UiLanguage;

/// Returns the first supported local preference or British English.
#[must_use]
pub fn preferred_ui_language() -> UiLanguage {
    #[cfg(windows)]
    {
        windows_preference().unwrap_or(UiLanguage::English)
    }
    #[cfg(not(windows))]
    {
        let locales = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"].map(std::env::var);
        select(
            locales
                .iter()
                .filter_map(|locale| locale.as_deref().ok())
                .flat_map(|locale| locale.split(':')),
        )
    }
}

fn select<'a>(mut locales: impl Iterator<Item = &'a str>) -> UiLanguage {
    locales
        .find_map(|locale| {
            let language = locale.split(['-', '_', '.', '@']).next()?;
            if language.eq_ignore_ascii_case("de") {
                Some(UiLanguage::German)
            } else if language.eq_ignore_ascii_case("en") || language == "C" || language == "POSIX"
            {
                Some(UiLanguage::English)
            } else {
                None
            }
        })
        .unwrap_or(UiLanguage::English)
}

#[cfg(windows)]
fn windows_preference() -> Option<UiLanguage> {
    use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    const MAX_CODE_UNITS: usize = 4096;
    let mut buffer = [0u16; MAX_CODE_UNITS];
    let mut length = u32::try_from(buffer.len()).ok()?;
    let mut count = 0;
    #[expect(
        unsafe_code,
        reason = "The writable UTF-16 buffer has exactly the supplied capacity and both counters live throughout the call."
    )]
    let success = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &raw mut count,
            buffer.as_mut_ptr(),
            &raw mut length,
        )
    };
    if success == 0 || count == 0 {
        return None;
    }
    let names = buffer.get(..usize::try_from(length).ok()?)?;
    let preferences = String::from_utf16(names).ok()?;
    Some(select(
        preferences.split('\0').take(usize::try_from(count).ok()?),
    ))
}

#[cfg(test)]
mod tests {
    use super::{UiLanguage, select};

    #[test]
    fn supported_languages_respect_priority_regions_and_posix_suffixes() {
        for (preferences, expected) in [
            ("fr-CA:de-CH:en", UiLanguage::German),
            ("de_DE.UTF-8", UiLanguage::German),
            ("EN-us:de-DE", UiLanguage::English),
            ("fr:it", UiLanguage::English),
            ("deceptive:en", UiLanguage::English),
            ("", UiLanguage::English),
        ] {
            assert_eq!(select(preferences.split(':')), expected);
        }
    }
}
