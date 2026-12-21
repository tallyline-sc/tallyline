// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Desktop import commands with an isolated Windows profile.

use super::{Local, TestDirectory, WAIT, image, image_with_sample, scan};
use std::fs;
use std::io;
use std::sync::mpsc;
use tallyline_adapter_files::api::StorageLayout;
use tallyline_app::api::{self, AttachmentWorker, ImportEvents};
use tallyline_capture::api::model::CaptureFolders;
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::model::UexEnvironment;
use tallyline_ui::api::model::{
    BackgroundEvent, FolderTicket, ImportRequest, ImportSelection, ImportState,
};

#[test]
fn desktop_import_checks_the_mapping_and_publishes_only_committed_new_images() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let layout = StorageLayout::portable(&area.0);
    assert!(layout.self_test().is_empty());
    let mut store = api::initialise_storage(&layout, &Local)?.cache;
    let left = area.0.join("left");
    let right = area.0.join("right");
    fs::create_dir(&left)?;
    fs::create_dir(&right)?;
    image(&left.join("original.png"))?;
    image(&right.join("copy.png"))?;
    image_with_sample(&right.join("second.png"), 71)?;
    let first = scan(&left)?.folder;
    let folders = CaptureFolders::default()
        .confirm(first.clone())
        .unwrap()
        .confirm(scan(&right)?.folder)
        .unwrap();
    let worker = AttachmentWorker::start(|| {})?;
    let (send, events) = mpsc::sync_channel(2);
    let submit = |request| {
        worker.import_session(&layout, Local, request, ImportEvents::offline(send.clone()))
    };
    let next = || events.recv_timeout(WAIT).map_err(io::Error::other);
    let single = || ImportRequest {
        selection: ImportSelection::One(first.clone()),
        mapping: Default::default(),
        ticket: FolderTicket::default(),
    };
    let mut stale = single();
    stale.mapping = stale
        .mapping
        .with_environment(GameEnvironment::Live, UexEnvironment::Ptu);
    assert!(submit(stale).is_err());
    let stopped = single();
    stopped.ticket.cancel();
    submit(stopped)?;
    assert!(matches!(next()?, BackgroundEvent::FolderScanned(result)
        if result.state == ImportState::Cancelled && result.imported == 0));
    submit(single())?;
    assert!(matches!(next()?, BackgroundEvent::CaptureImported(_)));
    assert!(matches!(next()?, BackgroundEvent::FolderScanned(result)
        if result.state == ImportState::Complete && result.imported == 1));
    submit(ImportRequest {
        selection: ImportSelection::All(folders),
        mapping: Default::default(),
        ticket: FolderTicket::default(),
    })?;
    assert!(matches!(next()?, BackgroundEvent::CaptureImported(_)));
    assert!(matches!(next()?, BackgroundEvent::FolderScanned(result)
        if result.state == ImportState::Complete && (result.imported, result.skipped) == (1, 2)));
    worker.finish()?;
    let mut count = 0;
    store
        .restore_captures(|_| {
            count += 1;
            Ok(())
        })
        .map_err(io::Error::other)?;
    assert_eq!(count, 2);
    Ok(())
}

#[test]
fn the_desktop_refuses_a_missing_register_without_creating_a_new_one() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let layout = StorageLayout::portable(&area.0);
    assert!(layout.self_test().is_empty());
    let path = layout.data().join("tallyline.db");
    let worker = AttachmentWorker::start(|| {})?;
    let (send, receive) = mpsc::sync_channel(2);
    let request = ImportRequest {
        selection: ImportSelection::One(scan(&area.0)?.folder),
        mapping: Default::default(),
        ticket: FolderTicket::default(),
    };
    let result = worker.import_session(&layout, Local, request, ImportEvents::offline(send));
    worker.finish()?;
    assert!(!path.try_exists()?);
    assert!(result.is_err());
    assert!(receive.try_recv().is_err());
    Ok(())
}

#[test]
fn the_queue_rechecks_a_single_interrupted_file_before_reimport() -> io::Result<()> {
    use tallyline_adapter_files::api::model::FileIntake;
    use tallyline_adapter_storage::api::SqliteReferenceCache;
    use tallyline_ui::api::model::{ImportIssue, RetryFile, RetryLookup, RetryResult};

    let area = TestDirectory::new()?;
    let layout = StorageLayout::portable(&area.0);
    assert!(layout.self_test().is_empty());
    let mut store = api::initialise_storage(&layout, &Local)?.cache;
    let database = layout.data().join("tallyline.db");
    let root = area.0.join("private-folder");
    fs::create_dir(&root)?;
    let path = root.join("private-file.png");
    image(&path)?;
    let connection = SqliteReferenceCache::reopen(&database).map_err(io::Error::other)?;
    let FileIntake::Checked { file, .. } = super::check_file(connection, &root, &path)? else {
        return Err(io::Error::other("expected pending decode"));
    };
    let folder = scan(&root)?.folder;
    let folders = CaptureFolders::default()
        .confirm(scan(&area.0)?.folder.disable())
        .unwrap()
        .confirm(folder.clone())
        .unwrap();
    let mut lookup = RetryLookup {
        folders,
        after: None,
        ticket: FolderTicket::default(),
    };
    assert!(matches!(
        api::review_refusal(&store, &lookup),
        RetryResult::End
    ));
    store
        .recover_interrupted_decodes()
        .map_err(io::Error::other)?;
    let original = fs::read(&path)?;
    fs::write(&path, b"different contents")?;
    let outcome = api::review_refusal(&store, &lookup);
    assert!(!format!("{outcome:?}").contains("private-"));
    let RetryResult::Found {
        file: shown,
        folders,
    } = outcome
    else {
        return Err(io::Error::other("missing retry"));
    };
    assert_eq!(folders, [1]);
    assert_eq!(shown.id, file.id);
    assert_eq!(shown.issue, ImportIssue::Interrupted);
    lookup.after = Some(file.id);
    assert!(matches!(
        api::review_refusal(&store, &lookup),
        RetryResult::End
    ));
    lookup.after = None;
    let worker = AttachmentWorker::start(|| {})?;
    let (send, receive) = mpsc::sync_channel(2);
    let submit = |file: RetryFile| {
        let request = ImportRequest {
            selection: ImportSelection::Retry {
                folder: folder.clone(),
                file: Box::new(file),
            },
            ticket: FolderTicket::default(),
            mapping: Default::default(),
        };
        worker.import_session(&layout, Local, request, ImportEvents::offline(send.clone()))
    };
    let next = || receive.recv_timeout(WAIT).map_err(io::Error::other);
    let mut stale = shown.clone();
    stale.issue = ImportIssue::Decode;
    assert!(submit(stale).is_err());
    let mut renamed = shown.clone();
    renamed.path.set_file_name("other.png");
    assert!(submit(renamed).is_err());
    submit(shown.clone())?;
    assert!(matches!(next()?, BackgroundEvent::FolderScanned(report)
        if report.imported == 0 && report.issues.get(&ImportIssue::Changed) == Some(&1)));
    fs::write(&path, original)?;
    image_with_sample(&root.join("unrelated.png"), 72)?;
    submit(shown.clone())?;
    assert!(
        matches!(next()?, BackgroundEvent::CaptureImported(image) if image.origin().id == file.id)
    );
    assert!(
        matches!(next()?, BackgroundEvent::FolderScanned(report) if report.imported == 1 && report.skipped == 0)
    );
    assert!(submit(shown).is_err());
    assert!(matches!(
        api::review_refusal(&store, &lookup),
        RetryResult::End
    ));
    worker.finish()?;
    Ok(())
}
