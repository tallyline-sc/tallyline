// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual import over a real temporary tree with a supplied per-attempt register.

use std::cell::Cell;
use std::fs::{self, File};
use std::io;
use std::ops::ControlFlow;
use std::path::Path;
use std::time::{Duration, SystemTime};

use tallyline_adapter_files::api::FolderImport;
use tallyline_adapter_files::api::model::{
    BatchStatus, FileStatus, FolderOutcome, ImportCounts, SetAsideReason,
};
use tallyline_capture::api::model::{ImportCutoff, WatchedFolder};
use tallyline_game::api::model::EnvironmentMapping;
use tallyline_workflows::api::CaptureQueue;

use super::folder::{Berlin, CAPTURED, Source};
use super::register::{Interruption, Register, Schedule};

#[test]
fn the_manual_scan_counts_committed_images_separately_from_old_or_rejected_inputs() -> io::Result<()>
{
    let [(_, bytes), (_, second_image), (_, ignored)] = super::supported_images()?;
    let source = Source::create("manual-scan", &bytes)?;
    let folder = source
        .folder
        .clone()
        .with_cutoff(ImportCutoff::newer_than(CAPTURED));
    let root = Path::new(folder.location().resolved());
    let copied = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    for (name, contents) in [
        ("copied.png", bytes.as_slice()),
        ("again.jpg", bytes.as_slice()),
        ("unsupported.avif", b"GIF89a".as_slice()),
        ("second.png", second_image.as_slice()),
        ("ignored.txt", ignored.as_slice()),
    ] {
        let path = root.join(name);
        fs::write(&path, contents)?;
        File::options()
            .write(true)
            .open(path)?
            .set_modified(copied)?;
    }
    let mapping = EnvironmentMapping::default();
    let job = FolderImport::new(&folder, &mapping, &Berlin);
    let mut register = Register::default();
    let mut queue = CaptureQueue::default();
    let mut refusals = 0;
    let batch = job.manual(
        Schedule::default,
        |_| None,
        &mut register,
        |outcome| {
            if let FolderOutcome::Imported(image) = outcome {
                queue.admit(image);
            } else if let FolderOutcome::SetAside(refusal) = outcome {
                assert_eq!(refusal.reason, SetAsideReason::UnsupportedFormat);
                refusals += 1;
            } else if let FolderOutcome::OutsideCutoff(time) = outcome {
                assert_eq!(time.timestamp(), CAPTURED);
            } else {
                assert!(matches!(
                    outcome,
                    FolderOutcome::Skipped(FileStatus::Imported)
                ));
            }
            ControlFlow::Continue(())
        },
    );
    assert!(matches!(batch.status, BatchStatus::Complete));
    assert_eq!(
        batch.counts,
        ImportCounts {
            imported: 2,
            skipped: 1,
            older: 1,
            issues: 1
        }
    );
    assert_eq!(refusals, 1);
    assert_eq!(queue.entries().len(), 2);
    assert_eq!(register.opens, 5);
    assert_eq!(register.reservations, 2);
    assert_eq!(register.entries.len(), 3);

    let second = job.manual(
        Schedule::default,
        |_| panic!("known"),
        &mut register,
        |_| ControlFlow::Continue(()),
    );
    assert!(matches!(second.status, BatchStatus::Complete));
    assert_eq!(
        second.counts,
        ImportCounts {
            imported: 0,
            skipped: 4,
            older: 1,
            issues: 0
        }
    );
    assert_eq!(register.reservations, 2);
    Ok(())
}

#[test]
fn a_register_error_stops_the_scan_before_opening_another_candidate() -> io::Result<()> {
    let [(_, bytes), ..] = super::supported_images()?;
    let source = Source::create("interrupted-scan", &bytes)?;
    let folder = &source.folder;
    fs::write(
        Path::new(folder.location().resolved()).join("second.jpg"),
        &bytes,
    )?;
    let mapping = EnvironmentMapping::default();
    let job = FolderImport::new(folder, &mapping, &Berlin);
    let mut register = Register {
        interruption: Interruption::LostAcknowledgement,
        ..Register::default()
    };
    let batch = job.manual(
        Schedule::default,
        |_| None,
        &mut register,
        |_| panic!("unconfirmed"),
    );
    assert!(matches!(batch.status, BatchStatus::RegisterError(_)));
    assert_eq!(batch.counts, ImportCounts::default());
    assert_eq!(register.opens, 1);
    assert_eq!(register.releases, 0);
    Ok(())
}

#[test]
fn cancellation_after_commit_preserves_the_result_and_stops_before_the_next_file() -> io::Result<()>
{
    let [(_, bytes), ..] = super::supported_images()?;
    let source = Source::create("cancel-scan", &bytes)?;
    let folder = &source.folder;
    fs::write(
        Path::new(folder.location().resolved()).join("copy.png"),
        &bytes,
    )?;
    let mapping = EnvironmentMapping::default();
    let job = FolderImport::new(folder, &mapping, &Berlin);
    let mut register = Register::default();
    let cancelled = Cell::new(false);
    let batch = job.manual(
        || Schedule::cancellable(&cancelled),
        |_| None,
        &mut register,
        |outcome| {
            assert!(matches!(outcome, FolderOutcome::Imported(_)));
            cancelled.set(true);
            ControlFlow::Continue(())
        },
    );
    assert!(matches!(batch.status, BatchStatus::Cancelled));
    assert_eq!(
        batch.counts,
        ImportCounts {
            imported: 1,
            ..ImportCounts::default()
        }
    );
    assert_eq!(register.opens, 1);
    assert_eq!(register.releases, 0);
    assert_eq!(register.committed.len(), 1);
    Ok(())
}

#[test]
fn an_unavailable_root_is_distinct_from_a_disabled_folder() -> io::Result<()> {
    let source = Source::create("missing-folder", b"GIF89a")?;
    let folder = &source.folder;
    let root = Path::new(folder.location().resolved());
    fs::rename(root, root.with_file_name("unavailable"))?;
    let mapping = EnvironmentMapping::default();
    let mut register = Register::unavailable();
    let run = |folder: &WatchedFolder, register: &mut Register<'_>| {
        FolderImport::new(folder, &mapping, &Berlin).manual(
            Schedule::default,
            |_| panic!("unavailable"),
            register,
            |_| panic!("no file"),
        )
    };
    let disabled = run(&folder.clone().disable(), &mut register);
    assert!(matches!(disabled.status, BatchStatus::Disabled));
    let missing = run(folder, &mut register);
    assert!(matches!(missing.status, BatchStatus::RootFailure(_)));
    assert_eq!(register.opens, 0);
    Ok(())
}
