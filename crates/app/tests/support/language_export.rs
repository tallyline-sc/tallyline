// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit offline export through the application entry point.

use super::test_directory::TestDirectory;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use tallyline_app::api;

const EXPORT: &str = "--export-language-template";

fn run(args: impl IntoIterator<Item = OsString>) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut started = false;
    let mut output = Vec::new();
    let result =
        api::enter_application(args, api::compiled_build_information(), &mut output, |_| {
            started = true;
            Ok(ExitCode::SUCCESS)
        });
    assert!(output.is_empty());
    assert!(!started);
    result
}

#[test]
fn r_l10n_1__the_installed_sources_are_unnecessary_for_headless_export() -> std::io::Result<()> {
    let scratch = TestDirectory::new()?;
    let output = super::run_headless(&scratch.0, &[EXPORT.as_ref(), scratch.0.as_os_str()])?;
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
    assert_eq!(fs::read_dir(&scratch.0)?.count(), 1);
    let source = scratch.0.join("en-GB");
    assert_eq!(
        fs::read_to_string(source.join("language.toml"))?,
        include_str!("../../../ui/languages/en-GB/language.toml")
    );
    assert_eq!(
        fs::read_to_string(source.join("LICENSE"))?,
        include_str!("../../../../LICENSE")
    );
    Ok(())
}

#[test]
fn r_l10n_1__offline_template_export_uses_only_the_commented_source_and_licence()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = TestDirectory::new()?;
    let parent = scratch.0.join("English source \u{1f4e6}");
    fs::create_dir(&parent)?;
    let result = run([EXPORT.into(), parent.clone().into_os_string()])?;
    assert_eq!(result, ExitCode::SUCCESS);
    assert_eq!(fs::read_dir(&parent)?.count(), 1);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/languages/en-GB");
    let mut expected = BTreeMap::new();
    for entry in fs::read_dir(source)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "ftl") || path.ends_with("language.toml") {
            expected.insert(path.file_name().unwrap().to_owned(), fs::read(path)?);
        }
    }
    expected.insert(
        "LICENSE".into(),
        include_bytes!("../../../../LICENSE").to_vec(),
    );
    let folder = parent.join("en-GB");
    assert_eq!(fs::read_dir(&folder)?.count(), expected.len());
    for (name, content) in expected {
        let path = folder.join(name);
        assert!(fs::symlink_metadata(&path)?.is_file());
        assert!(
            fs::read(&path)? == content,
            "Unexpected contents for {path:?}"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&folder)?.permissions().mode() & 0o077, 0);
        assert_eq!(
            fs::metadata(folder.join("language.toml"))?
                .permissions()
                .mode()
                & 0o077,
            0
        );
    }
    let edited = folder.join("menu.ftl");
    fs::write(&edited, "translation in progress")?;
    assert!(run([EXPORT.into(), parent.into_os_string()]).is_err());
    assert_eq!(fs::read_to_string(edited)?, "translation in progress");
    Ok(())
}

#[test]
fn r_l10n_1__invalid_export_arguments_never_create_a_directory_or_open_the_desktop()
-> std::io::Result<()> {
    let scratch = TestDirectory::new()?;
    let target = scratch.0.as_os_str();
    let missing = scratch.0.join("missing");
    let traversal = scratch.0.join("existing/..");
    fs::create_dir(scratch.0.join("existing"))?;
    for args in [
        vec![EXPORT.into()],
        vec!["--export-language-template=unexpected".into()],
        vec!["--build-info=unexpected".into()],
        vec![EXPORT.into(), OsString::new()],
        vec![EXPORT.into(), "relative".into()],
        vec![EXPORT.into(), target.into(), "--build-info".into()],
        vec!["--build-info".into(), EXPORT.into(), target.into()],
        vec![EXPORT.into(), target.into(), EXPORT.into()],
        vec![EXPORT.into(), missing.into_os_string()],
        vec![EXPORT.into(), traversal.into_os_string()],
    ] {
        let error = run(args).unwrap_err();
        assert!(!format!("{error:?}").contains("tallyline-bootstrap-"));
    }
    assert_eq!(fs::read_dir(&scratch.0)?.count(), 1);
    assert!(!scratch.0.join("en-GB").try_exists()?);
    let existing = scratch.0.join("en-GB");
    fs::create_dir(&existing)?;
    assert!(run([EXPORT.into(), target.into()]).is_err());
    assert_eq!(fs::read_dir(existing)?.count(), 0);
    Ok(())
}

#[cfg(unix)]
#[test]
fn r_l10n_1__export_refuses_a_linked_ancestor() -> std::io::Result<()> {
    let scratch = TestDirectory::new()?;
    let real = scratch.0.join("real:translations.");
    fs::create_dir(&real)?;
    fs::create_dir(real.join("child"))?;
    let link = scratch.0.join("link");
    std::os::unix::fs::symlink(&real, &link)?;
    assert!(run([EXPORT.into(), link.join("child").into_os_string()]).is_err());
    assert_eq!(fs::read_dir(real.join("child"))?.count(), 0);
    assert_eq!(
        run([EXPORT.into(), real.into_os_string()]).unwrap(),
        ExitCode::SUCCESS
    );
    Ok(())
}
