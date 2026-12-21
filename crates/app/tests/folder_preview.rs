// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder metadata work through the desktop command and event contracts.

#[path = "folder_preview/confirmation.rs"]
mod confirmation;
#[path = "support/test_directory.rs"]
mod test_directory;

use std::fs::{self, File};
use std::io;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};
use tallyline_app::api::FolderPreviewWorker;
use tallyline_capture::api::model::{FolderDepth, FolderSelection};
use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::{BackgroundEvent, FolderFailure, FolderRequest, FolderTicket};
use test_directory::TestDirectory;

const BOUNDARY: u64 = 1_767_225_610;
const WAIT: Duration = Duration::from_secs(5);

struct At(u64);

impl Clock for At {
    fn now(&self) -> Timestamp {
        Timestamp::from_seconds(self.0)
    }
}

fn request(directory: String) -> FolderRequest {
    FolderRequest {
        directory,
        cutoff: None,
        selection: FolderSelection::new(FolderDepth::Recursive),
        ticket: FolderTicket::default(),
    }
}

#[test]
fn folder_preview_estimates_a_private_tree_without_importing_or_retaining_paths() -> io::Result<()>
{
    let area = TestDirectory::new()?;
    let root = area.0.join("private-folder/StarCitizen/PTU/screenshots");
    fs::create_dir_all(root.join("nested"))?;
    for (name, seconds) in [
        ("nested/copied.jxr", BOUNDARY - 1),
        ("exact.png", BOUNDARY),
        ("ScreenShot-2026-01-01_00-00-00-ABC.jpg", BOUNDARY + 1),
        ("ignore.txt", BOUNDARY + 2),
    ] {
        File::create_new(root.join(name))?
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))?;
    }
    let (outgoing, events) = mpsc::sync_channel(1);
    let (wake, repaint) = mpsc::sync_channel(1);
    let worker = FolderPreviewWorker::start(At(BOUNDARY + 86_400), outgoing, move || {
        wake.try_send(()).unwrap()
    })?;
    worker
        .submit(request(root.to_str().unwrap().to_owned()))
        .expect("one scan");
    repaint.recv_timeout(WAIT).unwrap();
    let event = events.recv_timeout(WAIT).unwrap();
    assert!(!format!("{event:?}").contains("private-folder"));
    let BackgroundEvent::FolderPreviewed {
        result: Ok(estimate),
        ..
    } = event
    else {
        return Err(io::Error::other("expected a successful scan"));
    };
    assert_eq!(estimate.channel, Some(GameEnvironment::Ptu));
    assert_eq!(
        estimate.counts.lower_bound(),
        Some(Timestamp::from_seconds(BOUNDARY))
    );
    assert_eq!(estimate.counts.eligible(), 1);
    assert_eq!(estimate.counts.skipped(), 2);
    assert_eq!(
        estimate.counts.oldest_skipped(),
        Some(CaptureInstant::Uncertain(Timestamp::from_seconds(
            BOUNDARY - 1
        )))
    );
    assert_eq!(fs::read_dir(&root)?.count(), 4);
    assert_eq!(fs::read_dir(&area.0)?.count(), 1);
    fs::remove_dir_all(&root)?;
    worker
        .submit(request(root.to_str().unwrap().to_owned()))
        .expect("rescan");
    repaint.recv_timeout(WAIT).unwrap();
    assert!(matches!(
        events.recv_timeout(WAIT),
        Ok(BackgroundEvent::FolderPreviewed {
            result: Err(FolderFailure::Unavailable),
            ..
        })
    ));
    worker.finish()
}

#[test]
fn folder_preview_reports_an_invalid_cutoff_and_joins_with_a_full_inbox() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let (outgoing, events) = mpsc::sync_channel(1);
    let (wake, repaint) = mpsc::sync_channel(1);
    let worker = FolderPreviewWorker::start(At(0), outgoing, move || wake.try_send(()).unwrap())?;
    let path = area.0.to_str().unwrap();
    worker.submit(request(path.to_owned())).expect("one scan");
    repaint.recv_timeout(WAIT).unwrap();
    worker
        .submit(request(path.to_owned()))
        .expect("another scan");
    worker.finish()?;
    assert!(matches!(
        events.recv_timeout(WAIT),
        Ok(BackgroundEvent::FolderPreviewed {
            result: Err(FolderFailure::Clock),
            ..
        })
    ));
    assert!(events.try_recv().is_err());
    Ok(())
}

#[test]
fn folder_preview_uses_an_exclusive_custom_cutoff_instead_of_the_default_day() -> io::Result<()> {
    let area = TestDirectory::new()?;
    for (name, seconds) in [
        ("before.png", BOUNDARY - 1),
        ("exact.png", BOUNDARY),
        ("after.png", BOUNDARY + 1),
    ] {
        File::create_new(area.0.join(name))?
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))?;
    }
    let cutoff = Timestamp::from_seconds(BOUNDARY);
    for now in [BOUNDARY + 2 * 86_400, 0] {
        let (outgoing, events) = mpsc::sync_channel(1);
        let worker = FolderPreviewWorker::start(At(now), outgoing, || {})?;
        let mut query = request(area.0.to_str().unwrap().to_owned());
        query.cutoff = Some(cutoff);
        worker.submit(query).expect("custom cutoff");
        let BackgroundEvent::FolderPreviewed {
            result: Ok(estimate),
            ..
        } = events.recv_timeout(WAIT).unwrap()
        else {
            return Err(io::Error::other("expected a successful scan"));
        };
        assert_eq!(estimate.counts.lower_bound(), Some(cutoff));
        assert_eq!(estimate.counts.eligible(), 1);
        assert_eq!(estimate.counts.skipped(), 2);
        worker.finish()?;
    }
    Ok(())
}
