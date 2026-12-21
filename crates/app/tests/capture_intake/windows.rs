// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows handle binding during a manual scan.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc;

use tallyline_adapter_files::api::WindowsFolderSource;
use tallyline_app::api::AuthorisedFolder;
use tallyline_capture::api::model::{FolderDepth, FolderSelection};

use super::{
    AttachmentWorker, BackgroundEvent, CaptureFileRegister, ImportEvents, ImportIssue, Local,
    SqliteReferenceCache, TestDirectory, WAIT, image, scan,
};

#[test]
fn the_source_pins_the_file_and_parents_but_allows_the_writer_to_finish() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("root");
    let child = root.join("child");
    fs::create_dir_all(&child)?;
    let relative = Path::new(r"child\image.png");
    let path = root.join(relative);
    let writer = File::create_new(&path)?;
    let folder = scan(&root)?.folder;
    let mut source = WindowsFolderSource::default();
    assert!(source.open(&folder, relative).is_err());
    let recursive = folder.with_selection(FolderSelection::new(FolderDepth::Recursive));
    let handle = source
        .open(&recursive, relative)
        .map_err(io::Error::other)?;
    writer.set_len(12)?;
    drop(writer);
    assert_eq!(handle.metadata()?.len(), 12);
    drop(handle);
    assert!(fs::rename(&path, root.join("another.png")).is_err());
    assert!(fs::rename(&child, root.join("other")).is_err());
    assert!(fs::rename(&root, area.0.join("other")).is_err());
    drop(source);
    fs::rename(&root, area.0.join("other"))
}

#[test]
fn a_relative_name_cannot_select_an_alias_or_an_alternate_data_stream() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("root");
    fs::create_dir(&root)?;
    image(&area.0.join("outside.png"))?;
    image(&root.join("image.png"))?;
    fs::write(root.join("image.png:other.png"), b"stream")?;
    let folder = scan(&root)?.folder;
    let mut source = WindowsFolderSource::default();
    for path in [
        r"..\outside.png",
        r".\image.png",
        "image.png:other.png",
        "image.png/",
    ] {
        assert!(source.open(&folder, Path::new(path)).is_err(), "{path}");
    }
    assert!(source.open(&folder, &root.join("image.png")).is_err());
    Ok(())
}

#[test]
fn changed_bytes_with_identical_size_and_time_release_the_sqlite_reservation() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let database = area.0.join("application.db");
    let path = area.0.join("ScreenShot-2026-11-02_17-14-50-3A2.jpg");
    image(&path)?;
    let original = fs::read(&path)?;
    let modified = path.metadata()?.modified()?;
    let mut other = original.clone();
    other.reverse();
    let worker = AttachmentWorker::start(|| {})?;
    let run = |replacement: Option<Vec<u8>>| -> io::Result<_> {
        let changed = path.clone();
        let observe = move |_| {
            if let Some(other) = &replacement {
                let mut file = File::create(&changed).unwrap();
                file.write_all(other).unwrap();
                file.set_modified(modified).unwrap();
            }
            None
        };
        let store = SqliteReferenceCache::open(&database).map_err(io::Error::other)?;
        let register =
            CaptureFileRegister::for_folder(store, Local, WindowsFolderSource::default());
        let (send, events) = mpsc::sync_channel(2);
        let job = worker
            .import_folder(
                scan(&area.0)?,
                Local,
                register,
                observe,
                ImportEvents::offline(send),
            )
            .map_err(|_| io::Error::other("scan failed"))?;
        Ok((job, events))
    };
    let (_job, events) = run(Some(other))?;
    let BackgroundEvent::FolderScanned(summary) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("changed image was committed"));
    };
    assert_eq!(summary.imported, 0);
    assert_eq!(summary.issues.get(&ImportIssue::Declined), Some(&1));
    fs::write(&path, original)?;
    let (_retry, events) = run(None)?;
    assert!(matches!(
        events.recv_timeout(WAIT).unwrap(),
        BackgroundEvent::CaptureImported(_)
    ));
    fs::rename(&path, area.0.join("after-delivery.png"))?;
    worker.finish()?;
    Ok(())
}

#[derive(Default)]
struct Schedule {
    elapsed: std::cell::Cell<std::time::Duration>,
    path: std::path::PathBuf,
    stop: std::cell::Cell<bool>,
}

impl tallyline_adapter_files::api::ImportControl for Schedule {
    fn elapsed(&self) -> std::time::Duration {
        self.elapsed.get()
    }

    fn wait_until(&self, deadline: std::time::Duration) {
        self.elapsed.set(deadline);
    }

    fn cancelled(&self) -> bool {
        if File::options().write(true).open(&self.path).is_err() {
            self.stop.set(true);
        }
        self.stop.get()
    }
}

#[test]
fn cancellation_during_final_verification_frees_the_name_before_delivery() -> io::Result<()> {
    use tallyline_adapter_files::api::FolderImport;
    use tallyline_adapter_files::api::model::FolderOutcome;
    use tallyline_capture::api::model::FileArrival;

    let area = TestDirectory::new()?;
    let name = Path::new("ScreenShot-2026-11-02_17-14-50-3A2.jpg");
    let path = area.0.join(name);
    image(&path)?;
    let schedule = Schedule {
        path,
        ..Schedule::default()
    };
    let store =
        SqliteReferenceCache::open(area.0.join("application.db")).map_err(io::Error::other)?;
    let mut register =
        CaptureFileRegister::for_folder(store, Local, WindowsFolderSource::default());
    let scan = scan(&area.0)?;
    let job = FolderImport::new(&scan.folder, &scan.mapping, &Local);
    let result = job
        .run(
            name,
            FileArrival::Imported,
            &schedule,
            |_| None,
            &mut register,
        )
        .map_err(io::Error::other)?;
    assert!(matches!(result, FolderOutcome::Cancelled));
    assert!(schedule.stop.get());
    fs::rename(&schedule.path, area.0.join("unused.png"))
}
