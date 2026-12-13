// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compiled application identity before native bootstrap.

#![expect(
    non_snake_case,
    reason = "Requirement tags use the prescribed separator."
)]

#[path = "support/language_check.rs"]
mod language_check;
#[path = "support/language_export.rs"]
mod language_export;
#[path = "support/test_directory.rs"]
mod test_directory;

use tallyline_app::api::model::{BuildInformation, BuildKind, BuildTarget};

#[test]
fn r_nf_11_r_api_7__build_identity_uses_the_ci_tag_instead_of_cargo_package_version() {
    let info = BuildInformation::new(
        Some("v9.8.7"),
        Some("0123456789abcdef0123456789abcdef01234567"),
        BuildTarget::WindowsX64,
    )
    .unwrap();
    assert_eq!(info.kind(), BuildKind::Release);
    assert_eq!(info.version(), "9.8.7");
    assert_eq!(info.release_tag(), Some("v9.8.7"));
    assert_eq!(
        info.source_commit(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
}

#[test]
fn r_nf_11__development_identity_is_fixed_and_contains_no_release_claim() {
    let info = BuildInformation::new(None, None, BuildTarget::LinuxX64).unwrap();
    assert_eq!(info.kind(), BuildKind::Development);
    assert_eq!(info.version(), "0.0.0");
    assert_eq!(info.release_tag(), None);
    assert_eq!(info.source_commit(), None);
}

#[test]
fn r_nf_6__local_preview_admits_only_compiled_versions_and_display_preferences() {
    use tallyline_shared_kernel::api::model::SubmissionMode;
    use tallyline_workflows::api::DiagnosticPrivacy;
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage, UiScale};

    let build = BuildInformation::new(None, None, BuildTarget::LinuxX64).unwrap();
    let settings = AppSettings::from_persisted(Theme::HighContrast, true)
        .with_ui_language(UiLanguage::German)
        .with_ui_scale(UiScale::Percent175)
        .with_submission_mode(Some(SubmissionMode::Production));
    let privacy = DiagnosticPrivacy::new(&[], &[]).unwrap();

    let preview = tallyline_app::api::preview_local_diagnostics(
        build,
        settings.display_preferences(),
        &privacy,
    )
    .unwrap();

    let [identity, display] = preview.entries() else {
        panic!("Only build and display data belong in the local preview");
    };
    assert_eq!(identity.name(), "build.txt");
    assert_eq!(
        identity.text(),
        format!(
            "product=tallyline\nkind=development\nversion=0.0.0\n\
             target=x86_64-unknown-linux-gnu\nrustc={}\nonnx_runtime_pin=1.32.0",
            env!("CARGO_PKG_RUST_VERSION")
        )
    );
    assert_eq!(display.name(), "settings.txt");
    assert_eq!(
        display.text(),
        "theme=high_contrast\nui_language=de-DE\nui_scale_percent=175"
    );
}

#[test]
fn r_nf_6__released_local_preview_masks_identity_and_credential_values() {
    use tallyline_workflows::api::DiagnosticPrivacy;
    use tallyline_workflows::api::model::AppSettings;

    let build = BuildInformation::new(
        Some("v9.8.7"),
        Some("0123456789abcdef0123456789abcdef01234567"),
        BuildTarget::WindowsX64,
    )
    .unwrap();
    let privacy = DiagnosticPrivacy::new(&["9.8.7"], &["WiNdOwS", "system"]).unwrap();

    let preview = tallyline_app::api::preview_local_diagnostics(
        build,
        AppSettings::default().display_preferences(),
        &privacy,
    )
    .unwrap();

    let [identity, display] = preview.entries() else {
        panic!("Both preview sections must survive masking");
    };
    assert!(identity.text().contains("kind=release\nversion=[redacted]"));
    assert!(identity.text().contains("target=x86_64-pc-[redacted]-msvc"));
    assert!(
        identity
            .text()
            .contains("source_commit=0123456789abcdef0123456789abcdef01234567")
    );
    assert!(!identity.text().contains("9.8.7"));
    assert_eq!(
        display.text(),
        "theme=[redacted]\nui_language=[redacted]\nui_scale_percent=100"
    );
    let expected = serde_json::json!({
        "format_version": 1,
        "files": [
            {"name": "build.txt", "text": identity.text()},
            {"name": "settings.txt", "text": display.text()},
        ]
    });
    let directory = test_directory::TestDirectory::new().unwrap();
    let destination = directory.0.join("tallyline-diagnostics.json");
    assert!(!destination.exists());
    tallyline_app::api::save_local_diagnostics(
        &directory.0,
        preview.confirm_public_attachment_warning(),
    )
    .unwrap();
    let document: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&destination).unwrap()).unwrap();
    assert_eq!(document, expected);
    let next = tallyline_app::api::preview_local_diagnostics(
        BuildInformation::new(None, None, BuildTarget::LinuxX64).unwrap(),
        AppSettings::default().display_preferences(),
        &privacy,
    )
    .unwrap();
    assert!(
        tallyline_app::api::save_local_diagnostics(
            &directory.0,
            next.confirm_public_attachment_warning(),
        )
        .is_err()
    );
    let retained: serde_json::Value =
        serde_json::from_slice(&std::fs::read(destination).unwrap()).unwrap();
    assert_eq!(retained, expected);
    assert_eq!(std::fs::read_dir(&directory.0).unwrap().count(), 1);
}

#[test]
fn r_nf_11__partial_or_invalid_release_metadata_is_rejected() {
    for (tag, commit) in [
        (Some("v9.8.7"), None),
        (None, Some("0123456789abcdef0123456789abcdef01234567")),
        (
            Some("v09.8.7"),
            Some("0123456789abcdef0123456789abcdef01234567"),
        ),
        (
            Some("v9.8.7-rc.1"),
            Some("0123456789abcdef0123456789abcdef01234567"),
        ),
        (Some("v9.8.7"), Some("not-a-source-commit")),
        (Some(""), Some("")),
    ] {
        assert!(BuildInformation::new(tag, commit, BuildTarget::WindowsX64).is_err());
    }
}

#[test]
fn r_nf_11_r_sec_8__headless_identity_returns_before_the_native_bootstrap_port() {
    let info = BuildInformation::new(
        Some("v9.8.7"),
        Some("0123456789abcdef0123456789abcdef01234567"),
        BuildTarget::WindowsX64,
    )
    .unwrap();
    let called = std::cell::Cell::new(false);
    let mut output = Vec::new();
    let status = tallyline_app::api::enter_application(
        [std::ffi::OsString::from("--build-info")],
        Ok(info),
        &mut output,
        |_| {
            called.set(true);
            Ok(std::process::ExitCode::SUCCESS)
        },
    )
    .unwrap();
    assert_eq!(status, std::process::ExitCode::SUCCESS);
    assert!(!called.get());
    assert!(output.len() <= 1024);
    let report: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(report["schema_version"], 2);
    assert_eq!(report["rustc_version"], env!("CARGO_PKG_RUST_VERSION"));
    assert_eq!(report["kind"], "release");
    assert_eq!(report["version"], "9.8.7");
    assert_eq!(report["release_tag"], "v9.8.7");
    assert_eq!(
        report["source_commit"],
        "0123456789abcdef0123456789abcdef01234567"
    );
    assert_eq!(report["target"], "x86_64-pc-windows-msvc");
}

#[test]
fn r_nf_11_r_sec_8__invalid_metadata_or_query_never_enters_native_bootstrap() {
    for (arguments, info) in [
        (
            Vec::<std::ffi::OsString>::new(),
            BuildInformation::new(Some("v9.8.7"), None, BuildTarget::WindowsX64),
        ),
        (
            vec!["--check-language-template".into()],
            BuildInformation::new(None, None, BuildTarget::WindowsX64),
        ),
        (
            vec!["--check-language-template=invalid".into()],
            BuildInformation::new(None, None, BuildTarget::WindowsX64),
        ),
        (
            vec![
                "--build-info".into(),
                "--check-language-template".into(),
                "missing".into(),
            ],
            BuildInformation::new(None, None, BuildTarget::WindowsX64),
        ),
        (
            vec!["--build-info".into(), "--assets".into()],
            BuildInformation::new(None, None, BuildTarget::WindowsX64),
        ),
        (
            vec!["--assets".into(), "missing".into(), "--build-info".into()],
            BuildInformation::new(None, None, BuildTarget::WindowsX64),
        ),
    ] {
        let called = std::cell::Cell::new(false);
        let mut output = Vec::new();
        let result = tallyline_app::api::enter_application(arguments, info, &mut output, |_| {
            called.set(true);
            Ok(std::process::ExitCode::SUCCESS)
        });
        assert!(result.is_err());
        assert!(!called.get());
        assert!(output.is_empty());
    }
}

fn run_headless(
    directory: &std::path::Path,
    arguments: &[&std::ffi::OsStr],
) -> std::io::Result<std::process::Output> {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_tallyline"));
    command
        .args(arguments)
        .current_dir(directory)
        .env_clear()
        .env("PATH", "")
        .env("TALLYLINE_RELEASE_TAG", "v99.98.97")
        .env("TALLYLINE_RUSTC_VERSION", "0.0.0")
        .env(
            "TALLYLINE_RELEASE_COMMIT",
            "ffffffffffffffffffffffffffffffffffffffff",
        )
        .env("HOME", directory)
        .env("USERPROFILE", directory)
        .env("LOCALAPPDATA", directory.join("local"))
        .env("APPDATA", directory.join("roaming"))
        .env("XDG_DATA_HOME", directory.join("data"))
        .env("XDG_CONFIG_HOME", directory.join("config"))
        .env("XDG_STATE_HOME", directory.join("state"))
        .env("XDG_CACHE_HOME", directory.join("cache"))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(windows) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", windows);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn()?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        if child.try_wait()?.is_some() {
            break;
        }
        if std::time::Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "headless process exceeded its deadline",
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    child.wait_with_output()
}

#[test]
fn r_nf_11_r_sec_8__actual_headless_process_needs_no_resources_or_user_state() {
    let scratch = test_directory::TestDirectory::new().unwrap();
    let directory = &scratch.0;
    let output = run_headless(directory, &["--build-info".as_ref()]).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.len() <= 1024);
    assert!(output.stderr.is_empty());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let info = tallyline_app::api::compiled_build_information().unwrap();
    assert_eq!(report["schema_version"], 2);
    assert_eq!(report["rustc_version"], env!("CARGO_PKG_RUST_VERSION"));
    assert_eq!(report["product"], "tallyline");
    assert_eq!(output.stdout, format!("{report}\n").as_bytes());
    assert_eq!(report["version"], info.version());
    assert_eq!(report["target"], info.target().triple());
    assert_eq!(std::fs::read_dir(directory).unwrap().count(), 0);
}
