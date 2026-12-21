// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual imports across confirmed roots and register retention.

use super::{Authorised, Local, TestDirectory, WAIT, image, scan};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_storage::api::model::RegisterRetention;
use tallyline_app::api::model::FolderScan;
use tallyline_app::api::{AttachmentWorker, CaptureFileRegister, ImportEvents};
use tallyline_capture::api::model::{CaptureFolders, ImportCutoff};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::{BackgroundEvent, ImportIssue, ImportState, ImportSummary};

struct Later;

impl Clock for Later {
    fn now(&self) -> Timestamp {
        Timestamp::from_seconds(1_850_000_000)
    }
}

pub(super) fn start(
    worker: &AttachmentWorker,
    root: &Path,
    folders: CaptureFolders,
) -> io::Result<Receiver<BackgroundEvent>> {
    let store =
        SqliteReferenceCache::open(root.join("application.db")).map_err(io::Error::other)?;
    let register = CaptureFileRegister::for_folder(store, Later, Authorised);
    let (send, events) = mpsc::sync_channel(2);
    let FolderScan {
        mapping,
        timing,
        stability,
        ..
    } = scan(root)?;
    let _job = worker
        .import_all(
            FolderScan {
                folder: folders,
                mapping,
                timing,
                stability,
            },
            Local,
            register,
            RegisterRetention::default(),
            |_| None,
            ImportEvents::offline(send),
        )
        .map_err(|_| io::Error::other("scan failed"))?;
    Ok(events)
}

fn import(root: &Path, folders: CaptureFolders) -> io::Result<ImportSummary> {
    let worker = AttachmentWorker::start(|| {})?;
    let events = start(&worker, root, folders)?;
    let BackgroundEvent::FolderScanned(summary) =
        events.recv_timeout(WAIT).map_err(io::Error::other)?
    else {
        return Err(io::Error::other("unexpected image"));
    };
    worker.finish()?;
    Ok(summary)
}

#[test]
fn a_copy_in_another_root_protects_the_first_registration_until_both_are_missing() -> io::Result<()>
{
    let area = TestDirectory::new()?;
    let root = &area.0;
    let first = root.join("first");
    let other = root.join("other");
    fs::create_dir(&first)?;
    fs::create_dir(&other)?;
    let original = first.join("image.png");
    let copy = other.join("renamed.png");
    image(&original)?;
    let entry = super::retry::interrupted(&first, &original)?;
    let id = entry.observation().id;
    let folders = CaptureFolders::default()
        .confirm(scan(&first)?.folder)
        .unwrap()
        .confirm(scan(&other)?.folder)
        .unwrap();
    let read = || {
        SqliteReferenceCache::open(first.join("application.db"))
            .unwrap()
            .processed_file(id)
            .unwrap()
    };
    fs::rename(&original, &copy)?;
    let summary = import(&first, folders.clone())?;
    assert_eq!(summary.state, ImportState::Complete);
    assert_eq!(
        (summary.imported, summary.skipped, summary.older),
        (0, 1, 0)
    );
    assert_eq!(read().unwrap().observation(), entry.observation());
    fs::remove_file(&copy)?;
    let summary = import(&first, folders)?;
    assert_eq!(summary.state, ImportState::Complete);
    assert!(read().is_none());
    Ok(())
}

#[test]
fn an_unavailable_root_defers_expiry_and_still_checks_the_remaining_roots() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = &area.0;
    let missing = root.join("missing");
    let available = root.join("available");
    fs::create_dir(&missing)?;
    fs::create_dir(&available)?;
    let original = available.join("absent.png");
    image(&original)?;
    let entry = super::retry::interrupted(&available, &original)?;
    fs::remove_file(original)?;
    let other = available.join("second.png");
    super::image_with_sample(&other, 20)?;
    super::retry::interrupted(&available, &other)?;
    let folders = CaptureFolders::default()
        .confirm(scan(&missing)?.folder)
        .unwrap()
        .confirm(scan(&available)?.folder)
        .unwrap();
    fs::remove_dir(&missing)?;
    let summary = import(&available, folders)?;
    assert_eq!(summary.state, ImportState::RootFailure);
    assert_eq!(summary.issues, [(ImportIssue::Unreadable, 1)].into());
    assert_eq!((summary.imported, summary.skipped), (0, 1));
    let store = SqliteReferenceCache::open(available.join("application.db")).unwrap();
    assert_eq!(
        store
            .processed_file(entry.observation().id)
            .unwrap()
            .unwrap()
            .observation(),
        entry.observation()
    );
    Ok(())
}

#[test]
fn an_unhashed_cutoff_exclusion_or_an_unselected_path_keeps_the_registration() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = &area.0;
    let original = root.join("original.png");
    let other = root.join("other");
    fs::create_dir(&other)?;
    image(&original)?;
    let entry = super::retry::interrupted(root, &original)?;
    fs::rename(&original, root.join("renamed.png"))?;
    let cutoff = ImportCutoff::newer_than(Timestamp::from_seconds(2_000_000_000));
    let restricted = CaptureFolders::default()
        .confirm(scan(root)?.folder.with_cutoff(cutoff))
        .unwrap();
    let summary = import(root, restricted)?;
    assert_eq!((summary.imported, summary.older), (0, 1));
    let different = CaptureFolders::default()
        .confirm(scan(&other)?.folder)
        .unwrap();
    assert_eq!(import(root, different)?.state, ImportState::Complete);
    let disabled = CaptureFolders::default()
        .confirm(scan(root)?.folder.disable())
        .unwrap();
    assert_eq!(import(root, disabled)?.state, ImportState::Disabled);
    let store = SqliteReferenceCache::open(root.join("application.db")).unwrap();
    assert_eq!(
        store
            .processed_file(entry.observation().id)
            .unwrap()
            .unwrap()
            .observation(),
        entry.observation()
    );
    Ok(())
}

#[test]
fn the_global_batch_delivers_new_hashes_in_folder_order_then_one_summary() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = &area.0;
    let first = root.join("first");
    let last = root.join("last");
    fs::create_dir(&first)?;
    fs::create_dir(&last)?;
    let original = first.join("original.png");
    let second = last.join("other.png");
    image(&original)?;
    fs::copy(&original, last.join("renamed.png"))?;
    super::image_with_sample(&second, 21)?;
    let folders = CaptureFolders::default()
        .confirm(scan(&first)?.folder)
        .unwrap()
        .confirm(scan(&last)?.folder)
        .unwrap();
    let store = SqliteReferenceCache::open(root.join("application.db")).unwrap();
    let worker = AttachmentWorker::start(|| {})?;
    let events = start(&worker, root, folders)?;
    for path in [&original, &second] {
        let BackgroundEvent::CaptureImported(image) = events.recv_timeout(WAIT).unwrap() else {
            return Err(io::Error::other("missing image"));
        };
        let row = store.processed_file(image.origin().id).unwrap().unwrap();
        assert_eq!(row.observation().path, path);
    }
    let BackgroundEvent::FolderScanned(summary) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("missing summary"));
    };
    assert_eq!(summary.state, ImportState::Complete);
    assert_eq!((summary.imported, summary.skipped), (2, 1));
    assert!(summary.issues.is_empty());
    worker.finish()?;
    assert!(events.try_recv().is_err());
    Ok(())
}
