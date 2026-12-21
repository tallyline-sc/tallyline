// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit retries of a single source set aside before capture.

use super::{Local, TestDirectory, WAIT, check_file, image, intake_source, scan};
use std::io;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use tallyline_adapter_files::api::model::FileIntake;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_storage::api::model::{ProcessedFile, ProcessingState};
use tallyline_app::api::{AttachmentWorker, CaptureFileRegister, ImportEvents};
use tallyline_ui::api::model::{BackgroundEvent, ImportIssue, ImportState};

fn store(root: &Path) -> io::Result<SqliteReferenceCache> {
    SqliteReferenceCache::open(root.join("application.db")).map_err(io::Error::other)
}

pub(super) fn interrupted(root: &Path, path: &Path) -> io::Result<ProcessedFile> {
    let FileIntake::Checked { file, .. } = check_file(store(root)?, root, path)? else {
        return Err(io::Error::other("expected reservation"));
    };
    let mut storage = store(root)?;
    storage
        .recover_interrupted_decodes()
        .map_err(io::Error::other)?;
    storage
        .processed_file(file.id)
        .map_err(io::Error::other)?
        .ok_or_else(|| io::Error::other("missing registration"))
}

fn retry(
    worker: &AttachmentWorker,
    root: &Path,
    selected: ProcessedFile,
) -> io::Result<Receiver<BackgroundEvent>> {
    let (send, events) = mpsc::sync_channel(2);
    let register = CaptureFileRegister::for_folder(store(root)?, Local, intake_source());
    worker
        .retry_file(
            scan(root)?,
            Local,
            register,
            selected,
            |_| None,
            ImportEvents::offline(send),
        )
        .map_err(|_| io::Error::other("could not schedule retry"))?;
    Ok(events)
}

#[test]
fn retrying_an_interrupted_decode_imports_only_the_selected_image_once() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = &area.0;
    let original = root.join("ScreenShot-2026-11-02_17-14-50-3A2.jpg");
    image(&original)?;
    super::image_with_sample(&root.join("other.png"), 15)?;
    let selected = interrupted(root, &original)?;
    let id = selected.observation().id;
    let stale = store(root)?.processed_file(id).unwrap().unwrap();
    let worker = AttachmentWorker::start(|| {})?;
    let events = retry(&worker, root, selected)?;
    let BackgroundEvent::CaptureImported(first) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("no image"));
    };
    assert_eq!(first.origin().id, id);
    let BackgroundEvent::FolderScanned(summary) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("no result"));
    };
    assert_eq!(summary.state, ImportState::Complete);
    assert_eq!((summary.imported, summary.skipped), (1, 0));
    let entry = store(root)?.processed_file(id).unwrap().unwrap();
    assert_eq!(entry.state(), ProcessingState::Imported);
    assert_eq!(entry.observation(), stale.observation());
    let again = retry(&worker, root, stale)?;
    let BackgroundEvent::FolderScanned(summary) = again.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("repeated image"));
    };
    assert_eq!((summary.imported, summary.skipped), (0, 1));
    worker.finish()?;
    let mut restored = Vec::new();
    store(root)?
        .restore_captures(|capture| {
            restored.push(capture.origin());
            Ok(())
        })
        .unwrap();
    assert_eq!(restored, [first.origin()]);
    Ok(())
}

#[test]
fn replacing_a_selected_file_neither_decodes_nor_registers_the_new_contents() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = &area.0;
    let original = root.join("private.png");
    image(&original)?;
    let selected = interrupted(root, &original)?;
    let id = selected.observation().id;
    std::fs::write(&original, b"GIF89a")?;
    let worker = AttachmentWorker::start(|| {})?;
    let events = retry(&worker, root, selected)?;
    let BackgroundEvent::FolderScanned(summary) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("unexpected replacement"));
    };
    assert_eq!(summary.issues, [(ImportIssue::Changed, 1)].into());
    assert_eq!((summary.imported, summary.skipped), (0, 0));
    worker.finish()?;
    let entry = store(root)?.processed_file(id).unwrap().unwrap();
    assert_eq!(entry.state(), ProcessingState::Interrupted);
    assert!(matches!(
        check_file(store(root)?, root, &original)?,
        FileIntake::SetAside(_)
    ));
    Ok(())
}

#[test]
fn retrying_a_known_file_records_the_current_refusal_without_replacing_its_origin() -> io::Result<()>
{
    use tallyline_adapter_storage::api::model::{FileObservation, IntakeFailure};
    use tallyline_shared_kernel::api::Clock;

    let area = TestDirectory::new()?;
    let root = &area.0;
    let original = root.join("private.png");
    std::fs::write(&original, b"GIF89a")?;
    let scratch = TestDirectory::new()?;
    let FileIntake::SetAside(refusal) = check_file(store(&scratch.0)?, root, &original)? else {
        return Err(io::Error::other("expected format refusal"));
    };
    let file = refusal.fingerprint.unwrap();
    let observation = FileObservation {
        id: file.id,
        path: &original,
        size: file.size,
        modified: file.modified,
        observed: Local.now(),
    };
    let mut storage = store(root)?;
    storage.reserve_decode(observation).unwrap();
    storage.recover_interrupted_decodes().unwrap();
    let selected = storage.processed_file(file.id).unwrap().unwrap();
    let worker = AttachmentWorker::start(|| {})?;
    let events = retry(&worker, root, selected)?;
    let BackgroundEvent::FolderScanned(summary) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("unexpected image"));
    };
    assert_eq!(summary.issues, [(ImportIssue::Format, 1)].into());
    worker.finish()?;
    let entry = store(root)?.processed_file(file.id).unwrap().unwrap();
    assert_eq!(
        entry.state(),
        ProcessingState::Failed(IntakeFailure::Format)
    );
    assert_eq!(entry.observation(), observation);
    Ok(())
}
