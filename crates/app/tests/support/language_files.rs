// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Template input paths and cumulative read limits.

use super::{check, template};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

#[test]
fn r_l10n_1__the_checker_reads_only_bounded_regular_utf8_areas()
-> Result<(), Box<dyn std::error::Error>> {
    let scratch = template()?;
    let folder = scratch.0.join("en-GB");
    let file = folder.join("app.ftl");
    let original = fs::read(&file)?;
    let extra = folder.join("foreign-private-name.ftl");
    fs::write(&extra, "unrelated")?;
    let invalid = (ExitCode::FAILURE, "invalid template directory\n".to_owned());
    assert_eq!(check(&folder)?, invalid);
    fs::remove_file(extra)?;
    fs::write(&file, [0xff])?;
    assert_eq!(
        check(&folder)?,
        (ExitCode::FAILURE, "app.ftl: unreadable UTF-8 file\n".into())
    );
    fs::write(&file, vec![b'x'; 65_537])?;
    assert_eq!(
        check(&folder)?,
        (
            ExitCode::FAILURE,
            "app.ftl: template limit exceeded\n".into()
        )
    );
    fs::remove_file(&file)?;
    assert_eq!(
        check(&folder)?,
        (ExitCode::FAILURE, "app.ftl: missing file\n".into())
    );
    fs::create_dir(&file)?;
    assert_eq!(check(&folder)?, invalid);
    fs::remove_dir(&file)?;
    fs::write(&file, original)?;
    assert_eq!(check(&folder.join("..").join("en-GB"))?, invalid);
    assert_eq!(check(Path::new("relative"))?, invalid);
    assert_eq!(check(&folder)?, (ExitCode::SUCCESS, String::new()));

    #[cfg(unix)]
    {
        let link = scratch.0.join("link");
        std::os::unix::fs::symlink(&folder, &link)?;
        assert_eq!(check(&link)?, invalid);
        fs::remove_file(&file)?;
        std::os::unix::fs::symlink(folder.join("menu.ftl"), file)?;
        assert_eq!(check(&folder)?, invalid);
    }
    Ok(())
}

#[test]
fn r_l10n_1__each_file_and_the_total_must_fit_the_budget() -> Result<(), Box<dyn std::error::Error>>
{
    let scratch = template()?;
    let folder = scratch.0.join("en-GB");
    for name in [
        "about",
        "action",
        "app",
        "attachment",
        "credentials",
        "fan_kit",
        "feedback",
        "gallery",
    ] {
        let path = folder.join(format!("{name}.ftl"));
        let mut source = fs::read_to_string(&path)?;
        while source.len() + 2 < 65_536 {
            let count = (65_536 - source.len() - 3).min(3000);
            source.push_str("# ");
            source.push_str(&"x".repeat(count));
            source.push('\n');
        }
        source.push_str(&" ".repeat(65_536 - source.len()));
        fs::write(path, source)?;
    }
    assert_eq!(
        check(&folder)?,
        (
            ExitCode::FAILURE,
            "home.ftl: template limit exceeded\n".into()
        )
    );
    Ok(())
}
