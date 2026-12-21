// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder intake up to acknowledgement from the processed-file register.

use std::fs;
use std::io;
use std::path::Path;
use std::time::Duration;

use tallyline_adapter_files::api::model::{FileStatus, FolderOutcome};
use tallyline_adapter_files::api::{FileRegister, FolderImport};
use tallyline_capture::api::model::{FileArrival, WatchedFolder};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};

use super::folder::{Berlin, CAPTURED, NAME, Source};
use super::register::{Interruption, Register, Schedule};

fn import(
    relative: &Path,
    folder: &WatchedFolder,
    register: &mut Register<'_>,
) -> io::Result<FolderOutcome> {
    let mapping = EnvironmentMapping::default();
    let source = FolderImport::new(folder, &mapping, &Berlin);
    source.run(
        relative,
        FileArrival::Imported,
        &Schedule::default(),
        |time| {
            assert_eq!(time.timestamp(), CAPTURED);
            Some(GameEnvironment::Hotfix)
        },
        register,
    )
}

#[test]
fn the_first_copy_is_committed_with_its_source_before_returning_the_image() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let first = Source::create("folder-first", &bytes)?;
    let folder = &first.folder;
    let copy = Path::new("renamed.png");
    fs::write(Path::new(folder.location().resolved()).join(copy), bytes)?;
    let mut register = Register::default();
    let FolderOutcome::Imported(image) = import(Path::new(NAME), folder, &mut register)? else {
        panic!("expected an imported image")
    };
    assert_eq!(image.origin().time.timestamp(), CAPTURED);
    assert_eq!(
        register.lookup(image.origin().id)?,
        Some(FileStatus::Imported)
    );
    assert_eq!(
        register.committed.get(&image.origin().id),
        Some(&image.origin())
    );
    assert!(matches!(
        import(copy, folder, &mut register)?,
        FolderOutcome::Skipped(FileStatus::Imported)
    ));
    Ok(())
}

#[test]
fn a_declined_import_releases_its_own_reservation_and_allows_a_retry() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Source::create("source-declined", &bytes)?;
    let folder = &fixture.folder;
    let mut register = Register {
        interruption: Interruption::Declined,
        ..Register::default()
    };
    assert!(matches!(
        import(Path::new(NAME), folder, &mut register)?,
        FolderOutcome::Declined
    ));
    assert_eq!(register.releases, 1);
    assert_eq!(register.held, None);
    assert!(register.committed.is_empty());
    register.interruption = Interruption::None;
    assert!(matches!(
        import(Path::new(NAME), folder, &mut register)?,
        FolderOutcome::Imported(_)
    ));
    Ok(())
}

#[test]
fn neither_an_interrupted_commit_nor_a_lost_acknowledgement_releases_the_hash() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Source::create("uncertain-commit", &bytes)?;
    let folder = &fixture.folder;
    for issue in [Interruption::CommitError, Interruption::LostAcknowledgement] {
        let mut register = Register {
            interruption: issue,
            ..Register::default()
        };
        assert!(import(Path::new(NAME), folder, &mut register).is_err());
        assert_eq!(register.releases, 0);
        register.interruption = Interruption::None;
        let result = import(Path::new(NAME), folder, &mut register)?;
        if issue == Interruption::CommitError {
            assert!(matches!(result, FolderOutcome::TimedOut));
            assert!(register.held.is_some());
        } else {
            assert!(matches!(
                result,
                FolderOutcome::Skipped(FileStatus::Imported)
            ));
            assert_eq!(register.committed.len(), 1);
        }
        assert_eq!(register.reservations, 1);
        assert_eq!(register.releases, 0);
    }
    Ok(())
}

#[test]
fn cancelling_during_channel_lookup_must_also_report_release_failure() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Source::create("cancel-during-lookup", &bytes)?;
    let folder = &fixture.folder;
    let mapping = EnvironmentMapping::default();
    let source = FolderImport::new(folder, &mapping, &Berlin);
    for issue in [Interruption::None, Interruption::ReleaseError] {
        let schedule = Schedule::default();
        let mut register = Register {
            interruption: issue,
            ..Register::default()
        };
        let result = source.run(
            Path::new(NAME),
            FileArrival::Imported,
            &schedule,
            |_| {
                schedule.cancelled.set(true);
                None
            },
            &mut register,
        );
        assert_eq!(register.releases, 1);
        assert!(register.committed.is_empty());
        if issue == Interruption::None {
            assert!(matches!(result?, FolderOutcome::Cancelled));
            assert!(register.held.is_none());
        } else {
            assert!(matches!(result, Err(error) if error.to_string() == "release failed"));
        }
    }
    Ok(())
}

#[test]
fn the_clock_budget_includes_the_last_lookup_before_commit() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Source::create("late-channel-lookup", &bytes)?;
    let folder = &fixture.folder;
    let mapping = EnvironmentMapping::default();
    let source = FolderImport::new(folder, &mapping, &Berlin);
    for elapsed in [Duration::ZERO, Duration::from_secs(30)] {
        let schedule = Schedule::default();
        let mut register = Register::default();
        let result = source.run(
            Path::new(NAME),
            FileArrival::Imported,
            &schedule,
            |_| {
                schedule.elapsed.set(elapsed);
                None
            },
            &mut register,
        )?;
        if elapsed.is_zero() {
            assert!(matches!(result, FolderOutcome::ClockRegressed));
        } else {
            assert!(matches!(result, FolderOutcome::TimedOut));
        }
        assert!(register.committed.is_empty());
        assert!(register.held.is_none());
        assert_eq!(register.releases, 1);
    }
    Ok(())
}

#[test]
fn cancellation_during_lookup_does_not_record_an_unsupported_file_as_failed() -> io::Result<()> {
    let fixture = Source::create("cancel-during-header", b"GIF89a")?;
    let folder = &fixture.folder;
    let mapping = EnvironmentMapping::default();
    let source = FolderImport::new(folder, &mapping, &Berlin);
    let schedule = Schedule::default();
    let mut register = Register {
        on_lookup: Some(&schedule.cancelled),
        ..Register::default()
    };
    let result = source.run(
        Path::new(NAME),
        FileArrival::Imported,
        &schedule,
        |_| panic!("no channel lookup after cancellation"),
        &mut register,
    )?;
    assert!(matches!(result, FolderOutcome::Cancelled));
    assert!(register.entries.is_empty());
    assert_eq!(register.reservations, 0);
    assert_eq!(register.releases, 0);
    Ok(())
}

#[test]
fn cancelling_at_reservation_releases_the_claim_without_an_event() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let fixture = Source::create("cancel-on-reserve", &bytes)?;
    let folder = &fixture.folder;
    let mapping = EnvironmentMapping::default();
    let source = FolderImport::new(folder, &mapping, &Berlin);
    let schedule = Schedule::default();
    let cancel = || {
        schedule.cancelled.set(true);
        Ok(())
    };
    let mut register = Register {
        on_reserve: Some(&cancel),
        ..Register::default()
    };
    let result = source.run(
        Path::new(NAME),
        FileArrival::Imported,
        &schedule,
        |_| panic!("cancelled"),
        &mut register,
    )?;
    assert!(matches!(result, FolderOutcome::Cancelled));
    assert!(register.entries.is_empty());
    assert_eq!(register.releases, 1);
    Ok(())
}

#[test]
fn the_folder_policy_and_cancellation_precede_opening_the_source() -> io::Result<()> {
    let source = Source::create("before-open", b"GIF89a")?;
    let folder = &source.folder;
    let mut register = Register::unavailable();
    let mapping = EnvironmentMapping::default();
    let disabled = folder.clone().disable();
    for (folder, name, arrival) in [
        (&disabled, NAME, FileArrival::Imported),
        (folder, "../outside.jpg", FileArrival::Imported),
        (folder, "/absolute.png", FileArrival::Imported),
        (folder, "nested/example.png", FileArrival::Imported),
        (folder, "ignored.bin", FileArrival::Imported),
        (
            folder,
            NAME,
            FileArrival::Watched {
                first_seen: CAPTURED,
            },
        ),
    ] {
        let job = FolderImport::new(folder, &mapping, &Berlin);
        assert!(matches!(
            job.run(
                Path::new(name),
                arrival,
                &Schedule::default(),
                |_| panic!("excluded"),
                &mut register
            )?,
            FolderOutcome::Excluded
        ));
    }
    let schedule = Schedule::default();
    schedule.cancelled.set(true);
    let job = FolderImport::new(folder, &mapping, &Berlin);
    assert!(matches!(
        job.run(
            Path::new(NAME),
            FileArrival::Imported,
            &schedule,
            |_| panic!("cancelled"),
            &mut register
        )?,
        FolderOutcome::Cancelled
    ));
    assert_eq!(register.opens, 0);
    Ok(())
}

#[test]
fn the_job_cannot_open_an_expired_candidate() -> io::Result<()> {
    let source = Source::create("expired-open", b"GIF89a")?;
    let mapping = EnvironmentMapping::default();
    let job = FolderImport::new(&source.folder, &mapping, &Berlin);
    let schedule = Schedule::default();
    schedule.elapsed.set(Duration::from_secs(30));
    let mut register = Register::unavailable();
    let outcome = job.run(
        Path::new(NAME),
        FileArrival::Imported,
        &schedule,
        |_| panic!("expired"),
        &mut register,
    )?;
    assert!(matches!(outcome, FolderOutcome::TimedOut));
    assert_eq!(register.opens, 0);
    Ok(())
}
