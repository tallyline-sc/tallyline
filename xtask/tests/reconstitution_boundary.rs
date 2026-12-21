// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reconstitution is a storage boundary rather than a command shortcut.

use xtask::guard::SourceFile;
use xtask::reconstitution;
fn source(path: &str, text: &str) -> SourceFile {
    SourceFile {
        path: path.to_owned(),
        text: text.to_owned(),
    }
}
#[test]
fn commands_cannot_reconstitute_through_aliases_function_values_or_macros() {
    for text in [
        "Report::reconstitute(stored);",
        "Alias :: reconstitute (stored);",
        "let create = <Alias>::reconstitute; create(stored);",
        "macro_rules! restore { () => { Alias::reconstitute(stored) } }",
        "Alias::r#reconstitute(stored);",
    ] {
        assert_eq!(
            reconstitution::violations(&[source("crates/workflows/src/release.rs", text)]).len(),
            1
        );
        assert_eq!(
            reconstitution::violations(&[source("crates/app/src/worker.rs", text)]).len(),
            1
        );
        for path in [
            "crates/submission/src/submission_lifecycle.rs",
            "crates/submission/src/submission_withdrawal.rs",
        ] {
            assert_eq!(reconstitution::violations(&[source(path, text)]).len(), 1);
        }
        assert!(
            reconstitution::violations(&[source("crates/adapter-storage/src/queue.rs", text)])
                .is_empty()
        );
        assert!(
            reconstitution::violations(&[source(
                "crates/submission/tests/reconstitution.rs",
                text
            )])
            .is_empty()
        );
    }
}
#[test]
fn capture_reconstruction_is_declared_by_its_owners_and_called_only_by_storage() {
    for (owner, model) in [
        ("crates/capture/src/capture_time.rs", "CaptureTime"),
        (
            "crates/capture/src/folder_environment.rs",
            "ImportedCapture",
        ),
    ] {
        let definition = "pub fn reconstitute(stored: Stored) -> Option<Self> { build(stored) }";
        let call = format!("{model}::reconstitute(stored);");
        let files = [
            source(owner, definition),
            source("crates/adapter-storage/src/capture.rs", &call),
        ];
        assert!(reconstitution::violations(&files).is_empty(), "{model}");
        for path in [
            owner,
            "crates/capture/src/api/model.rs",
            "crates/ui/src/state.rs",
        ] {
            assert_eq!(
                reconstitution::violations(&[source(path, &call)]).len(),
                1,
                "{path}"
            );
        }
        let misplaced = source("crates/capture/src/api/model.rs", definition);
        assert_eq!(reconstitution::violations(&[misplaced]).len(), 1);
    }
}

#[test]
fn owning_definitions_do_not_allow_command_calls_in_the_same_file() {
    for path in [
        "crates/reporting/src/report.rs",
        "crates/submission/src/job/reconstitution.rs",
        "crates/reference-data/src/prior_history.rs",
        "crates/submission/src/submission_lifecycle.rs",
        "crates/submission/src/submission_withdrawal.rs",
    ] {
        assert!(
            reconstitution::violations(&[source(
                path,
                "pub fn reconstitute(stored: Stored) -> Self { build(stored) }"
            )])
            .is_empty()
        );
        assert_eq!(
            reconstitution::violations(&[source(
                path,
                "fn command() { Self::reconstitute(stored); }"
            )])
            .len(),
            1
        );
    }
    assert_eq!(
        reconstitution::violations(&[source(
            "crates/submission/src/job/submission_job.rs",
            "pub fn reconstitute(stored: Stored) -> Self { build(stored) }"
        )])
        .len(),
        1
    );
    assert_eq!(
        reconstitution::violations(&[source(
            "crates/workflows/src/release.rs",
            "fn reconstitute() {}"
        )])
        .len(),
        1
    );
}
#[test]
fn documentation_literals_and_longer_identifiers_are_not_calls() {
    let text = r####"
//! Report::reconstitute is reserved for storage.
/* nested /* Report::reconstitute() */ ignored */
let normal = "escaped \" Report::reconstitute()";
let raw = r###"\" Report::reconstitute()"###;
let bytes = br#"Report::reconstitute()"#;
let cstring = cr#"Report::reconstitute()"#;
let can_reconstitute = true;
"####;
    assert!(reconstitution::violations(&[source("crates/app/src/worker.rs", text)]).is_empty());
    let text = format!("{text}\nReport::reconstitute(stored);");
    let findings = reconstitution::violations(&[source("crates/app/src/worker.rs", &text)]);
    assert_eq!(findings.len(), 1);
    assert!(findings[0].contains("crates/app/src/worker.rs:10"));
}

#[test]
fn character_literals_and_lifetimes_cannot_hide_a_reconstruction_call() {
    for text in [
        r#"let quote = '"'; Report::reconstitute(stored);"#,
        r#"let quote = b'"'; Report::reconstitute(stored);"#,
        r#"let quote = '\''; Report::reconstitute(stored);"#,
        r#"let quote = '\u{22}'; Report::reconstitute(stored);"#,
        "let value: &'a str = \"fine\"; Report::reconstitute(stored);",
    ] {
        assert_eq!(
            reconstitution::violations(&[source("crates/app/src/worker.rs", text)]).len(),
            1
        );
    }
}
