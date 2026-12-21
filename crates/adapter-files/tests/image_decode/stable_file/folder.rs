// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Admission of screenshots with a folder cutoff before processing the file.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tallyline_adapter_files::api::model::{
    FileIntake, FolderIntake, FolderOutcome, StableFileSettings,
};
use tallyline_adapter_files::api::{self, FolderImport, StableFileGate};
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureTimeSettings, CaptureTimeSource, EnvironmentChoice, FileArrival, FolderAssignment,
    ImportCutoff, LocalResolution, PendingReason, WatchedFolder,
};
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{CaptureInstant, EnvironmentMapping, GameEnvironment};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{CivilTime, Timestamp};

use super::Fixture;

pub(super) const NAME: &str = "ScreenShot-2026-11-02_17-14-50-3A2.jpg";
pub(super) const CAPTURED: Timestamp = Timestamp::from_seconds(1_793_636_090);

const COPIED: u64 = 1_800_000_000;

pub(super) struct Berlin;

impl LocalTimeZone for Berlin {
    fn resolve(&self, local: CivilTime) -> LocalResolution {
        assert_eq!(Some(local), CivilTime::new(2026, 11, 2, 17, 14, 50));
        LocalResolution::Unique(CAPTURED)
    }
}

fn set_time(fixture: &Fixture, time: SystemTime) -> io::Result<()> {
    File::options()
        .write(true)
        .open(&fixture.path)?
        .set_modified(time)
}

fn observe(
    fixture: &Fixture,
    name: &str,
    arrival: FileArrival,
    cutoff: ImportCutoff,
) -> io::Result<StableFileGate> {
    let settings = FolderIntake::new(
        name,
        arrival,
        cutoff,
        CaptureTimeSettings::default(),
        &Berlin,
    );
    let file = File::open(&fixture.path)?;
    let gate = StableFileGate::for_folder(file, StableFileSettings::default(), settings);
    super::waiting(gate, 0, 750)
}

#[test]
fn the_folder_cutoff_precedes_even_the_register_lookup() -> io::Result<()> {
    let fixture = Fixture::create("older-than", b"GIF89a")?;
    set_time(
        &fixture,
        SystemTime::UNIX_EPOCH + Duration::from_secs(COPIED),
    )?;
    let gate = observe(
        &fixture,
        NAME,
        FileArrival::Imported,
        ImportCutoff::newer_than(CAPTURED),
    )?;
    let mut register = super::register::Register::unavailable();
    let result = gate.poll(|| Duration::from_millis(750), &mut register)?;
    let FileIntake::OutsideCutoff(time) = result else {
        return Err(io::Error::other("expected an excluded screenshot"));
    };
    assert_eq!(time.instant(), CaptureInstant::Certain(CAPTURED));
    Ok(())
}

#[test]
fn including_older_copies_preserves_the_original_screenshot_time() -> io::Result<()> {
    let [_, _, (_, bytes)] = super::supported_images()?;
    let fixture = Fixture::create("older-copy", &bytes)?;
    set_time(
        &fixture,
        SystemTime::UNIX_EPOCH + Duration::from_secs(COPIED),
    )?;
    let gate = observe(
        &fixture,
        NAME,
        FileArrival::Imported,
        ImportCutoff::include_older(),
    )?;
    let result = super::poll(gate, || Duration::from_millis(750), |_| Ok::<_, ()>(()));
    let Ok(FileIntake::Checked {
        time: Some(time), ..
    }) = result
    else {
        return Err(io::Error::other("expected a dated screenshot"));
    };
    assert_eq!(time.source(), CaptureTimeSource::FileName);
    assert_eq!(time.instant(), CaptureInstant::Certain(CAPTURED));
    Ok(())
}

#[test]
fn a_watched_file_uses_its_last_stable_modification_time() -> io::Result<()> {
    let fixture = Fixture::create("moving-copy", b"GIF89a")?;
    let copied = SystemTime::UNIX_EPOCH + Duration::from_secs(COPIED);
    set_time(&fixture, copied + Duration::from_secs(1))?;
    let first_seen = Timestamp::from_seconds(COPIED);
    let gate = observe(
        &fixture,
        "renamed.jpg",
        FileArrival::Watched { first_seen },
        ImportCutoff::newer_than(first_seen),
    )?;
    set_time(&fixture, copied)?;
    let gate = super::waiting(gate, 749, 1499)?;
    let gate = super::waiting(gate, 1498, 1499)?;
    let mut register = super::register::Register::unavailable();
    let result = gate.poll(|| Duration::from_millis(1499), &mut register)?;
    let FileIntake::OutsideCutoff(time) = result else {
        return Err(io::Error::other(
            "expected the final modification at the cutoff",
        ));
    };
    assert_eq!(time.source(), CaptureTimeSource::FileMtime);
    assert_eq!(time.instant(), CaptureInstant::Certain(first_seen));
    Ok(())
}

#[test]
fn a_pre_epoch_modification_never_reaches_the_register() -> io::Result<()> {
    let fixture = Fixture::create("pre-epoch", b"GIF89a")?;
    set_time(&fixture, SystemTime::UNIX_EPOCH - Duration::from_secs(1))?;
    let gate = observe(
        &fixture,
        "renamed.jpg",
        FileArrival::Imported,
        ImportCutoff::include_older(),
    )?;
    let mut register = super::register::Register::unavailable();
    let result = gate.poll(|| Duration::from_millis(750), &mut register)?;
    assert!(matches!(result, FileIntake::InvalidTime));
    Ok(())
}

struct ImportClock;

impl Clock for ImportClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_seconds(COPIED)
    }
}

pub(super) struct Source {
    directory: PathBuf,
    pub(super) folder: WatchedFolder,
}

impl Source {
    pub(super) fn create(label: &str, bytes: &[u8]) -> io::Result<Self> {
        let directory = crate::directory::directory(label)?;
        let root = directory
            .join("StarCitizen")
            .join("HOTFIX")
            .join("screenshots");
        fs::create_dir_all(&root)?;
        fs::write(root.join(NAME), bytes)?;
        let location = api::resolve_folder_location(&root).map_err(io::Error::other)?;
        let proposal = WatchedFolder::propose(location, &ImportClock)
            .ok_or_else(|| io::Error::other("initial cutoff"))?;
        Ok(Self {
            directory,
            folder: proposal.with_cutoff(ImportCutoff::include_older()),
        })
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let directory = std::mem::take(&mut self.directory);
        assert!(
            crate::directory::remove_directory(directory).is_ok(),
            "remove the test directory"
        );
    }
}

#[test]
fn only_a_checked_folder_image_carries_its_admission_and_original_channel_evidence()
-> io::Result<()> {
    let [_, _, (_, bytes)] = super::supported_images()?;
    let fixture = Source::create("folder-origin", &bytes)?;
    let folder = &fixture.folder;
    let mut history = GameVersionHistory::default();
    history
        .observe(CAPTURED, "4.9", None)
        .expect("version pair");
    for choice in [
        EnvironmentChoice::Automatic,
        EnvironmentChoice::AskEveryImage,
        EnvironmentChoice::Fixed(GameEnvironment::Ptu),
    ] {
        let folder = folder.clone().with_environment(choice);
        let mut register = super::register::Register::default();
        let mapping = EnvironmentMapping::default();
        let job = FolderImport::new(&folder, &mapping, &Berlin);
        let FolderOutcome::Imported(imported) = job.run(
            Path::new(NAME),
            FileArrival::Imported,
            &super::register::Schedule::default(),
            |time| {
                assert_eq!(time.instant(), CaptureInstant::Certain(CAPTURED));
                Some(GameEnvironment::Ptu)
            },
            &mut register,
        )?
        else {
            panic!("checked")
        };
        assert_eq!(
            register.committed.get(&imported.origin().id),
            Some(&imported.origin())
        );
        assert_eq!(imported.origin().time.timestamp(), CAPTURED);
        match (choice, imported.resolve(&history)) {
            (EnvironmentChoice::Automatic, FolderAssignment::EnvironmentPending(pending)) => {
                assert_eq!(
                    pending.reason(),
                    PendingReason::Conflict {
                        folder: GameEnvironment::Hotfix,
                        observed: GameEnvironment::Ptu
                    }
                )
            }
            (EnvironmentChoice::AskEveryImage, FolderAssignment::EnvironmentPending(pending)) => {
                assert_eq!(pending.reason(), PendingReason::AskEveryImage)
            }
            (EnvironmentChoice::Fixed(channel), FolderAssignment::Ready(ready)) => {
                assert_eq!(ready.channel(), channel)
            }
            _ => panic!("unexpected folder assignment"),
        }
    }
    Ok(())
}
