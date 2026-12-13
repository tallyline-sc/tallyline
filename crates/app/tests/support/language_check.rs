// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Offline checks of complete Fluent templates before desktop startup.

#[path = "language_files.rs"]
mod files;

use super::test_directory::TestDirectory;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use tallyline_app::api;

const CHECK: &str = "--check-language-template";

fn template() -> Result<TestDirectory, Box<dyn std::error::Error>> {
    let scratch = TestDirectory::new()?;
    let result = api::enter_application(
        [
            "--export-language-template".into(),
            scratch.0.as_os_str().to_owned(),
        ],
        api::compiled_build_information(),
        &mut Vec::new(),
        |_| Err("unexpected desktop bootstrap during export".into()),
    )?;
    assert_eq!(result, ExitCode::SUCCESS);
    Ok(scratch)
}

fn check(directory: &Path) -> Result<(ExitCode, String), Box<dyn std::error::Error>> {
    let mut output = Vec::new();
    let code = api::enter_application(
        [CHECK.into(), directory.as_os_str().to_owned()],
        api::compiled_build_information(),
        &mut output,
        |_| Err("unexpected desktop bootstrap during validation".into()),
    )?;
    Ok((code, String::from_utf8(output)?))
}

#[test]
fn r_l10n_1__offline_check_identifies_the_line_without_echoing_translation_text()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = template()?;
    let folder = scratch.0.join("en-GB");
    let file = folder.join("queue.ftl");
    let source = fs::read_to_string(&file)?;
    let (before, remaining) = source.split_once("queue-withdraw-row =").unwrap();
    let line = before.lines().count() + 1;
    let edited = format!(
        "{before}queue-withdraw-row ={}",
        remaining.replacen("{ $job }", "{ $unknown }", 1)
    );
    fs::write(&file, &edited)?;
    assert_eq!(
        check(&folder)?,
        (
            ExitCode::FAILURE,
            format!("queue.ftl:{line}: variable mismatch\n")
        )
    );
    assert_eq!(fs::read_to_string(file)?, edited);
    Ok(())
}

#[test]
fn r_l10n_1__the_real_command_checks_a_complete_edit_without_creating_a_profile()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = template()?;
    let folder = scratch.0.join("en-GB");
    let file = folder.join("menu.ftl");
    let original = fs::read_to_string(&file)?;
    let edited = original.replace("menu-help = Help", "menu-help = Aide (F1)");
    assert_ne!(original, edited);
    fs::write(&file, &edited)?;
    let args = [CHECK.as_ref(), folder.as_os_str()];
    let success = super::run_headless(&scratch.0, &args)?;
    assert!(success.status.success());
    assert!(success.stdout.is_empty());
    assert!(success.stderr.is_empty());
    assert_eq!(fs::read_to_string(&file)?, edited);

    fs::write(&file, format!("#invalid\n{edited}"))?;
    let refused = super::run_headless(&scratch.0, &args)?;
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(refused.stdout, b"menu.ftl:1: invalid Fluent syntax\n");
    assert!(refused.stderr.is_empty());
    assert_eq!(fs::read_dir(&scratch.0)?.count(), 1);
    Ok(())
}

#[test]
fn r_l10n_1__protected_notices_can_be_omitted_but_never_changed()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = template()?;
    let folder = scratch.0.join("en-GB");
    let file = folder.join("fan_kit.ftl");
    let notices = fs::read_to_string(&file)?;
    let (comments, _) = notices.split_once("fan_kit-trademark =").unwrap();
    let line = comments.lines().count() + 1;
    fs::write(&file, notices.replacen("Star Citizen", "Edited", 1))?;
    assert_eq!(
        check(&folder)?,
        (
            ExitCode::FAILURE,
            format!("fan_kit.ftl:{line}: protected text changed\n")
        )
    );
    fs::write(file, "# Use the protected English notices.\n")?;
    assert_eq!(check(&folder)?, (ExitCode::SUCCESS, String::new()));
    Ok(())
}

#[test]
fn r_l10n_1__ids_syntax_and_expression_limits_are_checked_before_use()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = template()?;
    let folder = scratch.0.join("en-GB");
    let file = folder.join("app.ftl");
    for (edited, expected) in [
        ("", "1: missing message app-name"),
        ("private-id = value", "1: unknown message in this area"),
        (
            "app-name = Tallyline\r\napp-name = Tallyline",
            "2: duplicate message",
        ),
        (
            "app-name = Tallyline\n    .label = Another",
            "1: unsupported template syntax",
        ),
        ("app-name = { app-name }", "1: unsupported template syntax"),
        ("app-name = { -word }", "1: unsupported template syntax"),
        (
            "app-name = { CALL(CALL()) }",
            "1: unsupported template syntax",
        ),
        (
            "app-name = { \"\\u12\u{e4}\" }",
            "1: unsupported template syntax",
        ),
        ("# Text \u{1f4e6}\napp-name =", "2: invalid Fluent syntax"),
        ("# Message\n-term = no", "2: unsupported template syntax"),
        ("app-name = Changed", "1: protected text changed"),
    ] {
        fs::write(&file, edited)?;
        assert_eq!(
            check(&folder)?,
            (ExitCode::FAILURE, format!("app.ftl:{expected}\n"))
        );
    }
    let nested = format!(
        "app-name = {}x{}",
        "{ $v ->\n   *[other] ".repeat(9),
        "\n    }".repeat(9)
    );
    for (edited, line) in [
        (nested, 9),
        ("#".repeat(4097), 1),
        ("\n".repeat(2049), 2049),
        ("a = text\n".repeat(513), 513),
        ("{ $x }".repeat(513), 1),
    ] {
        fs::write(&file, edited)?;
        assert_eq!(
            check(&folder)?,
            (
                ExitCode::FAILURE,
                format!("app.ftl:{line}: template limit exceeded\n")
            )
        );
    }
    Ok(())
}

#[test]
fn r_l10n_1__selectors_require_unique_keys_and_an_actual_default_at_each_depth()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = template()?;
    let folder = scratch.0.join("en-GB");
    let file = folder.join("review.ftl");
    let source = fs::read_to_string(&file)?;
    let (begin, _) = source.split_once("review-elapsed =").unwrap();
    let line = begin.lines().count() + 1;
    for variant in ["*}", "[one] One\n    *}", "[one] A\n   *[one] B\n    }"] {
        let edited = format!(
            "{begin}review-elapsed = {{ $unit ->\n   *[day] {{ $count ->\n    {variant}\n    }}"
        );
        fs::write(&file, edited)?;
        assert_eq!(
            check(&folder)?,
            (
                ExitCode::FAILURE,
                format!("review.ftl:{line}: unsupported template syntax\n")
            ),
            "{variant}"
        );
    }
    Ok(())
}

#[test]
fn r_l10n_1__fixed_legal_text_and_language_choices_cannot_be_substituted()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = template()?;
    let folder = scratch.0.join("en-GB");
    for (name, id) in [
        ("about.ftl", "about-warranty"),
        ("about.ftl", "about-unofficial"),
        ("settings.ftl", "settings-language_english"),
        ("settings.ftl", "settings-language_german"),
    ] {
        let file = folder.join(name);
        let source = fs::read_to_string(&file)?;
        let (before, _) = source.split_once(&format!("{id} =")).unwrap();
        let line = before.lines().count() + 1;
        fs::write(
            &file,
            source.replacen(&format!("{id} ="), &format!("{id} = Changed"), 1),
        )?;
        assert_eq!(
            check(&folder)?,
            (
                ExitCode::FAILURE,
                format!("{name}:{line}: protected text changed\n")
            )
        );
        fs::write(file, source)?;
    }
    Ok(())
}

#[test]
fn r_l10n_1__multiline_variables_allow_line_breaks_and_check_all_branches()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = template()?;
    let folder = scratch.0.join("en-GB");
    let file = folder.join("review.ftl");
    let source = fs::read_to_string(&file)?;
    let (begin, _) = source.split_once("review-elapsed =").unwrap();
    let line = begin.lines().count() + 1;
    let edited = source.replace("{ $count }", "{\n                $count }");
    for newline in ["\n", "\r\n"] {
        fs::write(&file, edited.lines().collect::<Vec<_>>().join(newline))?;
        assert_eq!(check(&folder)?, (ExitCode::SUCCESS, String::new()));
    }
    fs::write(
        &file,
        source.replacen("{ $count } day", "{ $extra } day", 1),
    )?;
    assert_eq!(
        check(&folder)?,
        (
            ExitCode::FAILURE,
            format!("review.ftl:{line}: variable mismatch\n")
        )
    );
    Ok(())
}
