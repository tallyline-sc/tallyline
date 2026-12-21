// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rechecking a preview before adding its folder to the session.

use super::{At, BOUNDARY, TestDirectory, WAIT, request};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use tallyline_app::api::FolderPreviewWorker;
use tallyline_capture::api::model::{FolderDepth, ImportCutoff, WatchedFolder};
use tallyline_shared_kernel::api::model::{FolderLocation, Timestamp};
use tallyline_ui::api::model::{
    BackgroundEvent, FolderAccess, FolderCheck, FolderFailure, FolderTicket,
};

fn preview(
    root: &Path,
    worker: &FolderPreviewWorker,
    events: &Receiver<BackgroundEvent>,
) -> io::Result<FolderTicket> {
    let path = root
        .to_str()
        .ok_or_else(|| io::Error::other("expected a Unicode path"))?;
    worker
        .submit(request(path.to_owned()))
        .map_err(|_| io::Error::other("worker busy"))?;
    let BackgroundEvent::FolderPreviewed {
        ticket,
        result: Ok(_),
    } = events.recv_timeout(WAIT).map_err(io::Error::other)?
    else {
        return Err(io::Error::other("expected a preview"));
    };
    Ok(ticket)
}

#[test]
fn folder_preview_confirmation_returns_only_the_previewed_folder_and_consumes_its_ticket()
-> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("private-folder");
    fs::create_dir(&root)?;
    let (outgoing, events) = mpsc::sync_channel(1);
    let worker = FolderPreviewWorker::start(At(BOUNDARY + 86_400), outgoing, || {})?;
    let ticket = preview(&root, &worker, &events)?;
    worker.confirm(ticket.clone()).expect("check folder");
    let event = events.recv_timeout(WAIT).unwrap();
    assert!(!format!("{event:?}").contains("private-folder"));
    let BackgroundEvent::FolderConfirmed {
        result: Ok(folder), ..
    } = event
    else {
        return Err(io::Error::other("expected a confirmed folder"));
    };
    assert_eq!(folder.location().as_os_str(), root.as_os_str());
    assert_eq!(
        folder.location().resolved(),
        root.canonicalize()?.as_os_str()
    );
    assert_eq!(
        folder.cutoff().lower_bound(),
        Some(Timestamp::from_seconds(BOUNDARY))
    );
    assert_eq!(folder.selection().depth(), FolderDepth::Recursive);
    worker.confirm(ticket).expect("replay check");
    assert!(matches!(
        events.recv_timeout(WAIT),
        Ok(BackgroundEvent::FolderConfirmed { result: Err(_), .. })
    ));
    worker.finish()
}

#[test]
fn folder_preview_confirmation_rejects_a_missing_root_and_a_stale_ticket_cannot_replace_the_latest_preview()
-> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("screenshots");
    fs::create_dir(&root)?;
    let (outgoing, events) = mpsc::sync_channel(1);
    let worker = FolderPreviewWorker::start(At(BOUNDARY), outgoing, || {})?;
    let stale = preview(&area.0, &worker, &events)?;
    let current = preview(&root, &worker, &events)?;
    worker.confirm(stale).expect("stale confirmation");
    assert!(matches!(
        events.recv_timeout(WAIT),
        Ok(BackgroundEvent::FolderConfirmed {
            result: Err(FolderFailure::Unavailable),
            ..
        })
    ));
    worker
        .confirm(current.clone())
        .expect("latest confirmation");
    assert!(matches!(
        events.recv_timeout(WAIT),
        Ok(BackgroundEvent::FolderConfirmed { ticket, result: Ok(folder) })
            if ticket.same_scan(&current) && folder.location().as_os_str() == root.as_os_str()
    ));
    let missing = preview(&root, &worker, &events)?;
    fs::remove_dir(&root)?;
    worker.confirm(missing).expect("missing root");
    assert!(matches!(
        events.recv_timeout(WAIT),
        Ok(BackgroundEvent::FolderConfirmed {
            result: Err(FolderFailure::Unavailable),
            ..
        })
    ));
    worker.finish()
}

#[test]
fn folder_preview_checks_the_confirmed_target_without_consuming_a_pending_proposal()
-> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("private-check");
    fs::create_dir(&root)?;
    let target = root.canonicalize()?;
    let (outgoing, events) = mpsc::sync_channel(1);
    let worker = FolderPreviewWorker::start(At(BOUNDARY), outgoing, || {})?;
    let proposal = preview(&area.0, &worker, &events)?;
    let check = |expected: &Path| -> io::Result<FolderAccess> {
        let location = FolderLocation::from_resolved(
            root.clone().into_os_string(),
            expected.as_os_str().to_owned(),
        )
        .ok_or_else(|| io::Error::other("expected absolute paths"))?;
        let ticket = FolderTicket::default();
        worker
            .check(FolderCheck {
                folder: WatchedFolder::at_cutoff(location, ImportCutoff::include_older()),
                ticket: ticket.clone(),
            })
            .map_err(|_| io::Error::other("worker busy"))?;
        let event = events.recv_timeout(WAIT).map_err(io::Error::other)?;
        assert!(!format!("{event:?}").contains("private-check"));
        let BackgroundEvent::FolderChecked {
            ticket: reply,
            access,
        } = event
        else {
            return Err(io::Error::other("expected folder access"));
        };
        assert!(reply.same_scan(&ticket));
        Ok(access)
    };
    assert_eq!(check(&target)?, FolderAccess::Available);
    assert_eq!(check(&area.0.canonicalize()?)?, FolderAccess::Changed);
    fs::remove_dir(&root)?;
    assert_eq!(check(&target)?, FolderAccess::Missing);
    fs::create_dir(&root)?;
    assert_eq!(check(&target)?, FolderAccess::Available);
    worker
        .confirm(proposal)
        .expect("confirmation still possible");
    assert!(matches!(
        events.recv_timeout(WAIT),
        Ok(BackgroundEvent::FolderConfirmed { result: Ok(_), .. })
    ));
    worker.finish()
}
