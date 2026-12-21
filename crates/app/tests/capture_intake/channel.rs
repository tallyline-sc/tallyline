// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder settings across scans and queue restoration.

use super::{Local, TestDirectory, WAIT, retention};
use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tallyline_adapter_storage::api::{SqliteReferenceCache, StorageError};
use tallyline_app::api::AttachmentWorker;
use tallyline_capture::api::model::{
    CaptureFolders, EnvironmentChoice, EnvironmentSource, FolderAssignment, FolderDepth,
    FolderSelection, FrozenAssignment, ImportCutoff, ImportedCapture,
};
use tallyline_game::api::model::{
    EnvironmentMapping, GameEnvironment, GameVersion, VersionAtCapture,
};
use tallyline_reference_data::api::ReferenceDataCache;
use tallyline_reference_data::api::model::{CachedReference, EndpointData, GameVersions};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{Timestamp, UexEnvironment};
use tallyline_ui::api::model::{BackgroundEvent, ImportState, ImportSummary};
use tallyline_workflows::api::CaptureQueue;

fn import_one(
    worker: &AttachmentWorker,
    root: &Path,
    folders: CaptureFolders,
) -> io::Result<(ImportedCapture, ImportSummary)> {
    let events = retention::start(worker, root, folders)?;
    let BackgroundEvent::CaptureImported(image) =
        events.recv_timeout(WAIT).map_err(io::Error::other)?
    else {
        return Err(io::Error::other("expected one new image"));
    };
    let BackgroundEvent::FolderScanned(summary) =
        events.recv_timeout(WAIT).map_err(io::Error::other)?
    else {
        return Err(io::Error::other("expected final counts"));
    };
    assert_eq!(summary.state, ImportState::Complete);
    assert!(summary.issues.is_empty());
    Ok((image, summary))
}

fn assert_restored(
    store: &mut SqliteReferenceCache,
    expected: &[ImportedCapture],
) -> io::Result<()> {
    let mut remaining = expected.iter();
    store
        .restore_captures(|capture| {
            let original = remaining
                .next()
                .ok_or_else(|| io::Error::other("unexpected queued capture"))?;
            assert_eq!(capture.origin(), original.origin());
            assert_eq!(capture.assignment(), original.assignment());
            Ok(())
        })
        .map_err(io::Error::other)?;
    assert_eq!(remaining.len(), 0, "missing queued captures");
    Ok(())
}

#[test]
fn revising_the_channel_preserves_a_renamed_capture_and_binds_only_new_content_after_reopen()
-> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("StarCitizen/LIVE/screenshots");
    fs::create_dir_all(&root)?;
    let first = root.join("first.png");
    super::image(&first)?;
    let folder = super::scan(&root)?.folder;
    let folders = CaptureFolders::default().confirm(folder.clone()).unwrap();
    let worker = AttachmentWorker::start(|| {})?;
    let (original_capture, counts) = import_one(&worker, &area.0, folders.clone())?;
    assert_eq!((counts.imported, counts.skipped), (1, 0));
    let live = FrozenAssignment::Bound {
        channel: GameEnvironment::Live,
        environment: UexEnvironment::Live,
        source: EnvironmentSource::Path,
    };
    assert_eq!(original_capture.assignment(), live);
    fs::rename(&first, root.join("renamed.png"))?;
    super::image_with_sample(&root.join("second.png"), 71)?;
    let revised = folder
        .clone()
        .with_environment(EnvironmentChoice::Fixed(GameEnvironment::Ptu));
    let (new_capture, counts) =
        import_one(&worker, &area.0, folders.revise(&folder, revised).unwrap())?;
    assert_eq!((counts.imported, counts.skipped), (1, 1));
    let ptu = FrozenAssignment::Bound {
        channel: GameEnvironment::Ptu,
        environment: UexEnvironment::Ptu,
        source: EnvironmentSource::Fixed,
    };
    assert_eq!(new_capture.assignment(), ptu);
    assert_ne!(original_capture.origin().id, new_capture.origin().id);
    worker.finish()?;

    let mut store = SqliteReferenceCache::open(area.0.join("application.db")).unwrap();
    assert_restored(&mut store, &[original_capture, new_capture])?;
    assert_eq!(
        store
            .processed_file(original_capture.origin().id)
            .unwrap()
            .unwrap()
            .observation()
            .path,
        first
    );
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_cap_1a_q_filters__revising_cutoff_extensions_and_depth_admits_only_new_files() -> io::Result<()>
{
    const BOUNDARY: u64 = 1_767_225_610;
    let area = TestDirectory::new()?;
    let root = area.0.join("StarCitizen/LIVE/screenshots");
    fs::create_dir_all(root.join("nested"))?;
    let samples = [
        ("first.png", 1, BOUNDARY + 2),
        ("exact.png", 2, BOUNDARY),
        ("another.jpg", 3, BOUNDARY + 2),
        ("nested/last.png", 4, BOUNDARY + 2),
    ];
    for (name, sample, seconds) in samples {
        let path = root.join(name);
        super::image_with_sample(&path, sample)?;
        File::options()
            .write(true)
            .open(path)?
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))?;
    }

    let worker = AttachmentWorker::start(|| {})?;
    let folder = super::scan(&root)?.folder;
    let mut folders = CaptureFolders::default();
    let mut admitted = Vec::new();
    let png: &[&str] = &["png"];
    let both: &[&str] = &["png", "jpg"];
    for (bound, depth, extensions, skipped, older) in [
        (BOUNDARY, FolderDepth::Direct, png, 0, 1),
        (BOUNDARY - 1, FolderDepth::Direct, png, 1, 0),
        (BOUNDARY - 1, FolderDepth::Direct, both, 2, 0),
        (BOUNDARY - 1, FolderDepth::Recursive, both, 3, 0),
    ] {
        let selection =
            FolderSelection::with_extensions(depth, extensions).map_err(io::Error::other)?;
        let proposal = folder
            .clone()
            .with_cutoff(ImportCutoff::newer_than(Timestamp::from_seconds(bound)))
            .with_selection(selection);
        folders = match folders.folders().first() {
            None => folders.confirm(proposal),
            Some(current) => folders.revise(current, proposal),
        }
        .expect("same folder throughout the scans");
        let (image, counts) = import_one(&worker, &area.0, folders.clone())?;
        assert_eq!(
            (counts.imported, counts.skipped, counts.older),
            (1, skipped, older)
        );
        admitted.push(image);
    }
    worker.finish()?;

    let mut store =
        SqliteReferenceCache::open(area.0.join("application.db")).map_err(io::Error::other)?;
    assert_restored(&mut store, &admitted)?;
    assert_eq!(admitted.len(), samples.len());
    for (image, (name, _, seconds)) in admitted.iter().zip(samples) {
        assert_eq!(
            image.origin().time.timestamp(),
            Timestamp::from_seconds(seconds)
        );
        let entry = store
            .processed_file(image.origin().id)
            .map_err(io::Error::other)?
            .expect("registration for the admitted file");
        assert_eq!(entry.observation().path, root.join(name));
    }
    Ok(())
}

fn restore_queue(store: &mut SqliteReferenceCache) -> io::Result<CaptureQueue> {
    let mut queue = CaptureQueue::default();
    store
        .restore_version_observations(|event| {
            queue
                .observe(&event)
                .map_err(|_| io::Error::other("invalid version history"))
        })
        .map_err(io::Error::other)?;
    store
        .restore_captures(|image| {
            queue.admit(image);
            Ok(())
        })
        .map_err(io::Error::other)?;
    Ok(queue)
}

fn pending_pair(area: &TestDirectory) -> io::Result<(ImportedCapture, ImportedCapture)> {
    let root = area.0.join("screenshots");
    fs::create_dir(&root)?;
    let folder = super::scan(&root)?
        .folder
        .with_environment(EnvironmentChoice::AskEveryImage);
    let folders = CaptureFolders::default()
        .confirm(folder)
        .map_err(|_| io::Error::other("invalid folder"))?;
    let worker = AttachmentWorker::start(|| {})?;
    let import = |name: &str, sample| -> io::Result<ImportedCapture> {
        let path = root.join(name);
        super::image_with_sample(&path, sample)?;
        File::options()
            .write(true)
            .open(path)?
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(Local.now().seconds()))?;
        Ok(import_one(&worker, &area.0, folders.clone())?.0)
    };
    let first = import("ScreenShot-2026-11-02_17-14-50-3A2.jpg", 70)?;
    let second = import("ScreenShot-2026-11-02_17-14-50-3A3.jpg", 71)?;
    worker.finish()?;
    Ok((first, second))
}

fn observation(at: Timestamp, live: &str) -> CachedReference {
    CachedReference::new(
        at,
        EndpointData::GameVersions(GameVersions {
            live: live.to_owned(),
            ptu: None,
        }),
    )
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_cap_3b_q_ocr__a_lost_reply_restores_the_chosen_target_and_capture_version_after_a_patch()
-> io::Result<()> {
    let area = TestDirectory::new()?;
    let (image, other) = pending_pair(&area)?;
    let database = area.0.join("application.db");
    let open = || SqliteReferenceCache::open(&database).map_err(io::Error::other);
    let mut store = open()?;
    let captured = image.origin().time.timestamp();
    assert!(captured < Local.now());
    store
        .commit_refresh(&observation(captured, "4.9"))
        .map_err(io::Error::other)?;
    let queue = restore_queue(&mut store)?;
    let mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Eptu, UexEnvironment::Live);
    let prepare =
        |mapping| queue.prepare_assignment(image.origin().id, GameEnvironment::Eptu, mapping);
    let choice = prepare(&mapping).expect("EPTU mapped to LIVE");
    let stale = prepare(&EnvironmentMapping::default()).expect("competing EPTU to PTU choice");
    store
        .commit_refresh(&observation(Local.now(), "5.0"))
        .map_err(io::Error::other)?;
    store
        .assign_capture(choice.expected(), choice.chosen())
        .map_err(io::Error::other)?;
    assert_eq!(queue.pending_image_count(), 2);
    assert_eq!(queue.next_pending_image_index(1), Some(0));
    drop(store);

    let mut reopened = open()?;
    assert!(matches!(
        reopened.assign_capture(stale.expected(), stale.chosen()),
        Err(StorageError::InvalidCache)
    ));
    let restored = restore_queue(&mut reopened)?;
    assert_eq!(restored.pending_image_count(), 1);
    assert_eq!(restored.next_pending_image_index(0), Some(1));
    let mut entries = restored.entries();
    let Some(FolderAssignment::Ready(ready)) = entries.next() else {
        return Err(io::Error::other("expected the saved channel"));
    };
    assert_eq!(ready.origin(), image.origin());
    assert_eq!(ready.source(), EnvironmentSource::User);
    assert_eq!(ready.channel(), GameEnvironment::Eptu);
    assert_eq!(ready.environment(), UexEnvironment::Live);
    assert_eq!(
        ready.version(),
        VersionAtCapture::Certain(GameVersion::new("4.9").expect("observed label"))
    );
    assert!(matches!(
        entries.next(),
        Some(FolderAssignment::EnvironmentPending(pending)) if pending.origin() == other.origin()
    ));
    assert_eq!(entries.len(), 0);
    Ok(())
}
