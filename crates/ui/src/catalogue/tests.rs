// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source completeness, formatting, fallback and translator guidance.

mod usage;
mod variables;

use super::{Catalogue, InvalidSetting, Message, Pack, pack};
use fluent_syntax::ast::Entry;
use std::collections::BTreeSet;

#[test]
fn every_translation_is_unique_and_has_a_typed_consumer() {
    let contract = Message::ALL
        .iter()
        .map(|message| message.id())
        .collect::<BTreeSet<_>>();
    assert_eq!(contract.len(), Message::ALL.len());
    for (tag, sources) in [("en-GB", pack::ENGLISH), ("de-DE", pack::GERMAN)] {
        let pack = Pack::load(tag, sources).unwrap();
        let mut keys = BTreeSet::new();
        for source in sources {
            let resource = fluent_syntax::parser::parse(*source).unwrap();
            for entry in resource.body {
                if let Entry::Message(item) = entry {
                    assert!(keys.insert(item.id.name.to_owned()));
                    assert!(item.attributes.is_empty());
                    if tag == "en-GB" {
                        assert!(item.comment.is_some());
                    }
                }
            }
        }
        assert_eq!(contract, keys.iter().map(String::as_str).collect());
        for &id in Message::ALL {
            if !id.dynamic() {
                assert!(pack.label(id).is_some(), "{tag} {id:?}");
            }
            if id.protected() {
                assert_eq!(
                    pack.label(id),
                    Some(Catalogue::english().unwrap().label(id))
                );
            }
        }
    }
}

#[test]
fn missing_and_unusable_translations_fall_back_per_message() {
    let english = Catalogue::english().expect("protected source");
    let mut german = Catalogue::german().expect("bundled translation");
    let partial = Pack::load(
        "de-DE",
        &["menu-home = { $missing }\nsettings-title = Local\nreview-elapsed = { $missing }"],
    )
    .expect("partial resource");
    std::sync::Arc::get_mut(&mut german.packs)
        .expect("private test catalogue")
        .german = Some(partial);
    assert_eq!(german.label(Message::SettingsTitle), "Local");
    for id in [Message::MenuHome, Message::SettingsTheme] {
        assert_eq!(german.label(id), english.label(id), "{id:?}");
    }
    assert_eq!(german.elapsed(2, "minute"), english.elapsed(2, "minute"));
}

#[test]
fn invalid_resources_and_missing_translations_never_expose_identifiers() {
    assert!(Pack::load("de-DE", &["broken = {"]).is_err());
    assert!(Pack::load("de-DE", &["duplicate = x", "duplicate = y"]).is_err());
    assert!(Pack::load("en-GB", &["missing =\n    .label = hidden"]).is_err());
    let partial = Pack::load("de-DE", &["menu-home = { $missing }"]).unwrap();
    assert!(partial.label(Message::MenuHome).is_none());
    assert!(partial.label(Message::SettingsTitle).is_none());
    let catalogue = Catalogue::german().unwrap();
    for key in [
        "settings.language",
        "settings.theme",
        "settings.ui_scale_percent",
        "unknown.key",
    ] {
        let warning = catalogue.invalid_setting(&InvalidSetting::new(key, None));
        assert!(!warning.contains(key));
        assert_ne!(warning, catalogue.label(Message::AppName));
    }
}

#[test]
fn rejected_limits_keep_exact_numbers_and_units_in_both_languages() {
    let english = Catalogue::english().unwrap();
    let german = Catalogue::german().unwrap();
    for (key, raw, en, de) in [
        (
            "settings.version_stamp_max_age_minutes",
            "31",
            ("31\u{a0}min", "30\u{a0}min"),
            ("31\u{a0}min", "30\u{a0}min"),
        ),
        (
            "settings.panel_reserve_mib",
            "1024",
            ("1,024\u{a0}MiB", "64\u{a0}MiB"),
            ("1.024\u{a0}MiB", "64\u{a0}MiB"),
        ),
        (
            "settings.ui_scale_percent",
            "101",
            ("101%", "100%"),
            ("101\u{a0}%", "100\u{a0}%"),
        ),
        (
            "settings.stock_percent",
            "-3",
            ("−3%", "20%"),
            ("−3\u{a0}%", "20\u{a0}%"),
        ),
        (
            "settings.stock_minimum",
            r#""17.50""#,
            ("17.50\u{a0}SCU", "16\u{a0}SCU"),
            ("17,50\u{a0}SCU", "16\u{a0}SCU"),
        ),
        (
            "settings.observation_age_ms",
            "3600001",
            ("3,600,001\u{a0}ms", "3,600,000\u{a0}ms"),
            ("3.600.001\u{a0}ms", "3.600.000\u{a0}ms"),
        ),
    ] {
        let issue = InvalidSetting::new(key, Some(raw));
        for (catalogue, (rejected, fallback)) in [(&english, en), (&german, de)] {
            let warning = catalogue.invalid_setting(&issue);
            assert!(warning.contains(rejected), "{warning}");
            assert!(warning.contains(fallback), "{warning}");
            assert!(!warning.contains(key));
        }
    }
}

#[test]
fn rejected_private_or_malformed_values_do_not_reach_the_notice_or_debug_output() {
    for (key, raw) in [
        ("settings.game_channel", "C:/example/private-path"),
        ("settings.language", "87654321"),
        ("unknown.secret", "23456789"),
        ("settings.stock_minimum", r#""private-name""#),
        ("settings.stock_percent", "123456789012345678901"),
        ("settings.ui_scale_percent", "125\nprivate-name"),
        ("settings.observation_age_ms", "123.4.5"),
        ("settings.version_stamp_max_age_minutes", "private-name"),
    ] {
        let issue = InvalidSetting::new(key, Some(raw));
        assert_eq!(issue, InvalidSetting::new(key, None));
        assert!(!format!("{issue:?}").contains(raw));
    }
}

#[test]
fn both_languages_resolve_named_parameters_and_plural_categories() {
    let english = Catalogue::english().unwrap();
    let german = Catalogue::german().unwrap();
    assert_eq!(english.elapsed(1, "minute"), "1 minute");
    assert_eq!(english.elapsed(2, "minute"), "2 minutes");
    for unit in ["second", "minute", "hour", "day"] {
        for count in [0, 1, 2, u128::MAX] {
            let label = german.elapsed(count, unit);
            assert!(label.starts_with(&count.to_string()));
            assert_ne!(label, english.elapsed(count, unit));
        }
    }
    for (rows, attempts) in [(1, 2), (2, 1), (12, 0)] {
        let summary = german.queue_overview("12:31 UTC", rows, attempts);
        assert!(summary.contains("12:31 UTC"));
        assert!(summary.contains(&rows.to_string()));
        assert!(summary.contains(&attempts.to_string()));
        assert_ne!(summary, english.queue_overview("12:31 UTC", rows, attempts));
    }
}
