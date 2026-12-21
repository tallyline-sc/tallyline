// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual folder scans through the serial application worker and desktop events.

#[path = "capture_intake/channel.rs"]
mod channel;
#[cfg(windows)]
#[path = "capture_intake/desktop.rs"]
mod desktop;
#[path = "capture_intake/inspection.rs"]
mod inspection;
#[path = "capture_intake/retention.rs"]
mod retention;
#[path = "capture_intake/retry.rs"]
mod retry;
#[path = "support/test_directory.rs"]
mod test_directory;
#[path = "capture_intake/versions.rs"]
mod versions;
#[cfg(windows)]
#[path = "capture_intake/windows.rs"]
mod windows;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::sync::mpsc::{self, SyncSender};
use std::time::Duration;

use tallyline_adapter_files::api::model::FileIntake;
use tallyline_adapter_files::api::model::{
    CommitDecision, FileFingerprint, FileReservation, FileStatus, FolderAdmission, FolderScanIssue,
    SetAsideReason, StableFileSettings,
};
use tallyline_adapter_files::api::{self, FileRegister, FolderRegister, StableFileGate};
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_storage::api::model::OriginalPresence;
use tallyline_app::api::CaptureFileRegister;
use tallyline_app::api::model::FolderScan;
use tallyline_app::api::{AttachmentWorker, AttachmentWorkerError, ImportEvents};
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureFolders, CaptureTimeSource, FolderAssignment, LocalResolution, PendingReason,
    WatchedFolder,
};
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{CaptureId, CivilTime, Timestamp};
use tallyline_ui::api::model::{BackgroundEvent, ImportIssue, ImportState};
use test_directory::TestDirectory;

const WAIT: Duration = Duration::from_secs(5);

struct Local;

impl Clock for Local {
    fn now(&self) -> Timestamp {
        Timestamp::from_seconds(1_793_636_095)
    }
}

impl LocalTimeZone for Local {
    fn resolve(&self, _: CivilTime) -> LocalResolution {
        LocalResolution::Unique(Timestamp::from_seconds(1_793_636_090))
    }
}

#[derive(Default)]
struct Register {
    rows: BTreeMap<CaptureId, FileStatus>,
    ack: Option<SyncSender<()>>,
}

impl FileRegister for Register {
    type Error = io::Error;

    fn lookup(&mut self, id: CaptureId) -> io::Result<Option<FileStatus>> {
        Ok(self.rows.get(&id).copied())
    }

    fn reserve(&mut self, file: FileFingerprint) -> io::Result<FileReservation> {
        assert_eq!(self.rows.insert(file.id, FileStatus::Decoding), None);
        Ok(FileReservation::Acquired)
    }

    fn record_if_vacant(
        &mut self,
        file: FileFingerprint,
        _: &SetAsideReason,
    ) -> io::Result<Option<FileStatus>> {
        Ok(self.rows.insert(file.id, FileStatus::Failed))
    }

    fn fail_reserved(&mut self, file: FileFingerprint, _: &SetAsideReason) -> io::Result<()> {
        assert_eq!(
            self.rows.insert(file.id, FileStatus::Failed),
            Some(FileStatus::Decoding)
        );
        Ok(())
    }

    fn release(&mut self, file: FileFingerprint) -> io::Result<()> {
        assert_eq!(self.rows.remove(&file.id), Some(FileStatus::Decoding));
        Ok(())
    }
}

impl FolderRegister for Register {
    fn open(&mut self, folder: &WatchedFolder, name: &Path) -> Result<File, FolderScanIssue> {
        Ok(File::open(
            Path::new(folder.location().resolved()).join(name),
        )?)
    }

    fn delivered(&mut self, id: CaptureId) -> io::Result<()> {
        assert_eq!(self.rows.get(&id), Some(&FileStatus::Imported));
        Ok(())
    }

    fn commit(&mut self, admission: FolderAdmission<'_>) -> io::Result<CommitDecision> {
        assert_eq!(
            self.rows.insert(admission.file().id, FileStatus::Imported),
            Some(FileStatus::Decoding)
        );
        if let Some(ack) = &self.ack {
            ack.send(())
                .map_err(|_| io::Error::other("private-folder"))?;
        }
        Ok(CommitDecision::Committed)
    }
}

fn scan(root: &Path) -> io::Result<FolderScan> {
    let location = api::resolve_folder_location(root).map_err(io::Error::other)?;
    let folder =
        WatchedFolder::propose(location, &Local).ok_or_else(|| io::Error::other("folder"))?;
    let stability = StableFileSettings::new(Duration::from_millis(1), Default::default())
        .map_err(|_| io::Error::other("limits"))?;
    Ok(FolderScan {
        folder,
        mapping: Default::default(),
        stability,
        timing: Default::default(),
    })
}

fn image(path: &Path) -> io::Result<()> {
    image_with_sample(path, 70)
}

fn image_with_sample(path: &Path, sample: u8) -> io::Result<()> {
    let encoder = png::Encoder::new(File::create_new(path)?, 1, 1);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&[sample])?;
    writer.finish()?;
    Ok(())
}

#[test]
fn one_committed_image_reaches_the_desktop_before_the_scan_totals() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("private-folder/StarCitizen/LIVE/screenshots");
    fs::create_dir_all(&root)?;
    let first = root.join("ScreenShot-2026-11-02_17-14-50-3A2.jpg");
    image(&first)?;
    fs::copy(&first, root.join("ScreenShot-2026-11-02_17-14-50-000.jpg"))?;
    let (send, events) = mpsc::sync_channel(1);
    let worker = AttachmentWorker::start(|| {})?;
    let _job = worker
        .import_folder(
            scan(&root)?,
            Local,
            Register::default(),
            |_| Some(GameEnvironment::Ptu),
            ImportEvents::offline(send),
        )
        .unwrap();
    let BackgroundEvent::CaptureImported(image) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("expected the committed image"));
    };
    assert_eq!(image.origin().time.source(), CaptureTimeSource::FileName);
    assert_eq!(
        image.origin().time.timestamp(),
        Timestamp::from_seconds(1_793_636_090)
    );
    let mut history = GameVersionHistory::default();
    history.observe(Local.now(), "4.9", Some("4.10")).unwrap();
    let FolderAssignment::EnvironmentPending(pending) = image.resolve(&history) else {
        return Err(io::Error::other("expected an environment conflict"));
    };
    assert_eq!(
        pending.reason(),
        PendingReason::Conflict {
            folder: GameEnvironment::Live,
            observed: GameEnvironment::Ptu
        }
    );
    let event = events.recv_timeout(WAIT).unwrap();
    assert!(!format!("{event:?}").contains("private-folder"));
    let BackgroundEvent::FolderScanned(summary) = event else {
        return Err(io::Error::other("expected final counts"));
    };
    assert_eq!(summary.state, ImportState::Complete);
    assert_eq!(
        (summary.imported, summary.skipped, summary.older),
        (1, 1, 0)
    );
    assert!(summary.issues.is_empty());
    worker.finish()?;
    assert!(events.try_recv().is_err());
    Ok(())
}

#[test]
fn an_unconfirmed_write_never_publishes_the_image_or_the_storage_error() -> io::Result<()> {
    let area = TestDirectory::new()?;
    image(&area.0.join("private-folder.png"))?;
    let (ack, lost) = mpsc::sync_channel(1);
    drop(lost);
    let register = Register {
        ack: Some(ack),
        ..Register::default()
    };
    let (send, events) = mpsc::sync_channel(1);
    let worker = AttachmentWorker::start(|| {})?;
    let _job = worker
        .import_folder(
            scan(&area.0)?,
            Local,
            register,
            |_| None,
            ImportEvents::offline(send),
        )
        .unwrap();
    let event = events.recv_timeout(WAIT).unwrap();
    assert!(!format!("{event:?}").contains("private-folder"));
    let BackgroundEvent::FolderScanned(summary) = event else {
        return Err(io::Error::other(
            "unexpected image after a lost acknowledgement",
        ));
    };
    assert_eq!(summary.state, ImportState::RegisterError);
    assert_eq!(summary.imported, 0);
    let (retry, later) = mpsc::sync_channel(2);
    let _retry = worker
        .import_folder(
            scan(&area.0)?,
            Local,
            Register::default(),
            |_| None,
            ImportEvents::offline(retry),
        )
        .unwrap();
    let BackgroundEvent::FolderScanned(blocked) = later.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("retried before reconciliation"));
    };
    assert_eq!(blocked.state, ImportState::RegisterError);
    assert_eq!(blocked.imported, 0);
    worker.finish()?;
    assert!(events.try_recv().is_err());
    Ok(())
}

#[test]
fn an_unsupported_file_and_a_size_limit_reach_the_queue_as_separate_counts() -> io::Result<()> {
    let area = TestDirectory::new()?;
    fs::write(area.0.join("private-input.png"), b"GIF89a")?;
    fs::write(area.0.join("another.bmp"), b"GIF89a different")?;
    fs::write(area.0.join("huge.png"), [0; 257])?;
    let mut job = scan(&area.0)?;
    let limits =
        tallyline_adapter_files::api::model::ImageIntakeSettings::new(256, 100, 100, 100).unwrap();
    job.stability = StableFileSettings::new(Duration::from_millis(1), limits).unwrap();
    let (send, events) = mpsc::sync_channel(1);
    let worker = AttachmentWorker::start(|| {})?;
    let _job = worker
        .import_folder(
            job,
            Local,
            Register::default(),
            |_| None,
            ImportEvents::offline(send),
        )
        .unwrap();
    let event = events.recv_timeout(WAIT).unwrap();
    assert!(!format!("{event:?}").contains("private-input"));
    let BackgroundEvent::FolderScanned(summary) = event else {
        return Err(io::Error::other("unexpected image after refusal"));
    };
    assert_eq!(summary.state, ImportState::Complete);
    assert_eq!(summary.imported, 0);
    assert_eq!(
        summary.issues,
        [(ImportIssue::Format, 2), (ImportIssue::FileSize, 1)].into()
    );
    worker.finish()
}

#[test]
fn shared_event_delivery_does_not_share_cancellation_between_scans() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let worker = AttachmentWorker::start(|| {})?;
    let (send, receive) = mpsc::sync_channel(1);
    let events = ImportEvents::offline(send);
    let run = || -> io::Result<_> {
        worker
            .import_folder(
                scan(&area.0)?,
                Local,
                Register::default(),
                |_| None,
                events.clone(),
            )
            .map_err(|_| io::Error::other("scan failed"))
    };
    let first = run()?;
    let complete = || {
        assert!(matches!(
            receive.recv_timeout(WAIT),
            Ok(BackgroundEvent::FolderScanned(result)) if result.state == ImportState::Complete
        ));
    };
    complete();
    first.cancel();
    let _next = run()?;
    complete();
    worker.finish()
}

#[test]
fn a_full_event_queue_does_not_prevent_shutdown_or_start_the_next_import() -> io::Result<()> {
    let area = TestDirectory::new()?;
    image(&area.0.join("private.png"))?;
    let (ack, committed) = mpsc::sync_channel(1);
    let register = Register {
        ack: Some(ack),
        ..Register::default()
    };
    let (send, events) = mpsc::sync_channel(1);
    send.send(BackgroundEvent::GameVersionsRejected).unwrap();
    let worker = AttachmentWorker::start(|| {})?;
    let _job = worker
        .import_folder(
            scan(&area.0)?,
            Local,
            register,
            |_| None,
            ImportEvents::offline(send.clone()),
        )
        .unwrap();
    committed.recv_timeout(WAIT).unwrap();
    let another = || {
        worker.import_folder(
            scan(&area.0).unwrap(),
            Local,
            Register::default(),
            |_| None,
            ImportEvents::offline(send.clone()),
        )
    };
    let _queued = another().unwrap();
    assert!(matches!(another(), Err(AttachmentWorkerError::Busy)));
    worker.finish()?;
    assert!(matches!(
        events.try_recv(),
        Ok(BackgroundEvent::GameVersionsRejected)
    ));
    assert!(events.try_recv().is_err());
    Ok(())
}

#[test]
fn the_file_gate_remembers_a_refusal_across_renaming_and_restart() -> io::Result<()> {
    use tallyline_adapter_storage::api::model::{IntakeFailure, ProcessingState};

    let area = TestDirectory::new()?;
    let original = area.0.join("private.png");
    let other = area.0.join("copy.png");
    let database = area.0.join("application.db");
    fs::write(&original, b"GIF89a")?;
    let check = |path: &Path| {
        let store = SqliteReferenceCache::open(&database).map_err(io::Error::other)?;
        check_file(store, &area.0, path)
    };
    let FileIntake::SetAside(refusal) = check(&original)? else {
        return Err(io::Error::other("expected format refusal"));
    };
    let file = refusal.fingerprint.unwrap();
    fs::rename(&original, &other)?;
    assert!(
        matches!(check(&other)?, FileIntake::Skipped { file: current, status: FileStatus::Failed } if current.id == file.id)
    );
    let store = SqliteReferenceCache::open(&database).map_err(io::Error::other)?;
    let entry = store
        .processed_file(file.id)
        .map_err(io::Error::other)?
        .unwrap();
    assert_eq!(
        entry.state(),
        ProcessingState::Failed(IntakeFailure::Format)
    );
    assert_eq!(entry.observation().path, original);
    assert_eq!(entry.observation().observed, Local.now());
    Ok(())
}

#[test]
fn a_checked_image_still_owned_at_shutdown_cannot_trigger_an_automatic_second_decode()
-> io::Result<()> {
    use tallyline_adapter_files::api::StorageLayout;
    use tallyline_app::api as app;

    let area = TestDirectory::new()?;
    let layout = StorageLayout::portable(&area.0);
    assert!(layout.self_test().is_empty());
    let original = area.0.join("original.png");
    let other = area.0.join("copy.png");
    image(&original)?;
    let check = |path: &Path| {
        let start = app::initialise_storage(&layout, &Local)?;
        check_file(start.cache, &area.0, path)
    };
    let FileIntake::Checked { file, .. } = check(&original)? else {
        return Err(io::Error::other("expected committed reservation"));
    };
    fs::copy(&original, &other)?;
    assert!(
        matches!(check(&other)?, FileIntake::Skipped { file: current, status: FileStatus::Failed } if current.id == file.id)
    );
    Ok(())
}

fn check_file(store: SqliteReferenceCache, root: &Path, path: &Path) -> io::Result<FileIntake> {
    let mut register = CaptureFileRegister::for_folder(store, Local, intake_source());
    let relative = path.strip_prefix(root).map_err(io::Error::other)?;
    let handle = register
        .open(&scan(root)?.folder, relative)
        .map_err(io::Error::other)?;
    let gate = StableFileGate::new(handle, Default::default());
    let FileIntake::Waiting { gate, retry_at } = gate
        .poll(|| Duration::ZERO, &mut register)
        .map_err(io::Error::other)?
    else {
        return Err(io::Error::other("expected quiet period"));
    };
    gate.poll(|| retry_at, &mut register)
        .map_err(io::Error::other)
}

fn intake_source() -> impl tallyline_app::api::AuthorisedFolder {
    #[cfg(windows)]
    {
        api::WindowsFolderSource::default()
    }
    #[cfg(not(windows))]
    {
        Authorised
    }
}

struct Authorised;

impl tallyline_app::api::AuthorisedFolder for Authorised {
    fn open(&mut self, folder: &WatchedFolder, relative: &Path) -> Result<File, FolderScanIssue> {
        Ok(File::open(
            Path::new(folder.location().resolved()).join(relative),
        )?)
    }

    fn original_presence(
        &mut self,
        roots: &CaptureFolders,
        folder: &WatchedFolder,
        relative: &Path,
    ) -> OriginalPresence {
        assert!(roots.active().any(|root| root == folder));
        assert_eq!(relative.components().count(), 1);
        let root = Path::new(folder.location().resolved());
        match root.join(relative).symlink_metadata() {
            Ok(_) => OriginalPresence::Present,
            Err(error) if error.kind() == io::ErrorKind::NotFound && root.is_dir() => {
                OriginalPresence::Missing
            }
            Err(_) => OriginalPresence::Unknown,
        }
    }

    fn confirms(&mut self, _: &FolderAdmission<'_>) -> bool {
        true
    }
}

#[test]
fn the_worker_commits_once_and_restores_the_original_capture_when_a_copy_is_scanned()
-> io::Result<()> {
    let area = TestDirectory::new()?;
    let database = area.0.join("application.db");
    let original = area.0.join("ScreenShot-2026-11-02_17-14-50-3A2.jpg");
    image(&original)?;
    let worker = AttachmentWorker::start(|| {})?;
    let run = || -> io::Result<_> {
        let store = SqliteReferenceCache::open(&database).map_err(io::Error::other)?;
        let register = CaptureFileRegister::for_folder(store, Local, intake_source());
        let (send, events) = mpsc::sync_channel(2);
        let _task = worker
            .import_folder(
                scan(&area.0)?,
                Local,
                register,
                |_| None,
                ImportEvents::offline(send),
            )
            .map_err(|_| io::Error::other("scan failed"))?;
        Ok(events)
    };
    let events = run()?;
    let BackgroundEvent::CaptureImported(first) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("no committed image"));
    };
    let BackgroundEvent::FolderScanned(summary) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("no counts"));
    };
    assert_eq!(summary.imported, 1);
    let reader = rusqlite::Connection::open(&database).map_err(io::Error::other)?;
    let pending: u32 = reader
        .query_row("SELECT COUNT(*) FROM capture_imports", [], |row| row.get(0))
        .unwrap();
    assert_eq!(pending, 0, "delivered import is still outstanding");
    drop(reader);
    fs::rename(&original, area.0.join("copy.png"))?;
    let BackgroundEvent::FolderScanned(summary) = run()?.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("copied image imported twice"));
    };
    assert_eq!((summary.imported, summary.skipped), (0, 1));
    worker.finish()?;
    let mut store = SqliteReferenceCache::open(database).map_err(io::Error::other)?;
    let mut restored = Vec::new();
    store
        .restore_captures(|capture| {
            restored.push((capture.origin(), capture.assignment()));
            Ok(())
        })
        .map_err(io::Error::other)?;
    assert_eq!(restored, [(first.origin(), first.assignment())]);
    assert_eq!(
        store
            .processed_file(first.origin().id)
            .map_err(io::Error::other)?
            .unwrap()
            .observation()
            .path,
        original
    );
    Ok(())
}
