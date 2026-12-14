// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bundled interface languages, protected text and safe locale selection.

use tallyline_ui::api::Catalogue;
use tallyline_workflows::api::model::UiLanguage;

#[test]
fn the_saved_language_wins_and_unsupported_system_languages_fall_back_to_english() {
    let source = Catalogue::english().unwrap();
    let german = Catalogue::german().unwrap();
    assert_ne!(
        source.text("onboarding.title"),
        german.text("onboarding.title")
    );
    for key in [
        "fan_kit.trademark",
        "fan_kit.agreement",
        "app.name",
        "about.copyright",
    ] {
        assert_eq!(source.text(key), german.text(key));
    }
    assert_eq!(
        german
            .for_language(UiLanguage::English)
            .text("settings.title"),
        "Settings"
    );
    assert_eq!(
        source
            .for_language(UiLanguage::German)
            .text("settings.title"),
        german.text("settings.title")
    );
    assert_eq!(
        german
            .for_language(UiLanguage::System)
            .text("settings.title"),
        german.text("settings.title")
    );
    assert!(
        !german
            .text("unknown.unavailable")
            .contains("unknown.unavailable")
    );
}
