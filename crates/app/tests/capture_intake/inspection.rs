// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local review of a registered capture and its original contents.

use super::{TestDirectory, WAIT, retention};
use std::fs;
use std::io;
use std::path::Path;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_app::api::{self, AttachmentWorker};
use tallyline_capture::api::model::{CaptureFolders, CaptureTimeSource};
use tallyline_shared_kernel::api::model::{CaptureId, ImageRaster, Timestamp};
use tallyline_ui::api::model::{
    BackgroundEvent, CaptureInspection, CaptureRequest, CaptureReview, CaptureReviewFailure,
    InspectionTicket,
};
use tallyline_workflows::api::TextDetector;
use tallyline_workflows::api::model::{
    AnchorLines, AnchorReadError, LocateMiss, ManualPanels, PanelProposal, ProfileMiss,
};

struct Incomplete;

impl TextDetector for Incomplete {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe(
            "SHOP INVENTORY",
            [[6., 2.], [10., 2.], [10., 4.], [6., 4.]],
            None,
        )
    }
}

const CAPTURE_SECONDS: u64 = 1_793_636_090;

fn screenshot(path: &Path, sample: u8) -> io::Result<()> {
    let encoder = png::Encoder::new(fs::File::create(path)?, 12, 10);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&[sample; 120])?;
    writer.finish()?;
    fs::File::options()
        .write(true)
        .open(path)?
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(CAPTURE_SECONDS))
}

#[test]
fn an_interrupted_decode_is_unavailable_for_inspection() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let path = area.0.join("interrupted.png");
    screenshot(&path, 127)?;
    let file = super::retry::interrupted(&area.0, &path)?;
    let mut store =
        SqliteReferenceCache::open(area.0.join("application.db")).map_err(io::Error::other)?;
    assert!(
        store
            .review_source(file.observation().id)
            .map_err(io::Error::other)?
            .is_none()
    );
    Ok(())
}

#[test]
fn an_imported_capture_can_be_corrected_only_with_its_original_bytes() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("StarCitizen/LIVE/screenshots");
    fs::create_dir_all(&root)?;
    let source = root.join("ScreenShot-2026-11-02_17-14-50-3A2.jpg");
    screenshot(&source, 127)?;
    let folders = CaptureFolders::default()
        .confirm(super::scan(&root)?.folder)
        .unwrap();
    let worker = AttachmentWorker::start(|| {})?;
    let events = retention::start(&worker, &area.0, folders)?;
    let BackgroundEvent::CaptureImported(first) = events.recv_timeout(WAIT).unwrap() else {
        return Err(io::Error::other("expected an imported screenshot"));
    };
    assert!(matches!(
        events.recv_timeout(WAIT).unwrap(),
        BackgroundEvent::FolderScanned(_)
    ));
    worker.finish()?;
    let mut store =
        SqliteReferenceCache::open(area.0.join("application.db")).map_err(io::Error::other)?;
    let id = first.origin().id;
    let source_for = |store: &mut SqliteReferenceCache| store.review_source(id).unwrap().unwrap();
    let request = |ticket, operation| CaptureRequest {
        ticket: InspectionTicket(ticket),
        id,
        operation,
    };
    for ticket in 1..=2 {
        assert!(matches!(
            api::inspect_capture(
                source_for(&mut store),
                request(ticket, CaptureInspection::Locate),
                Some(&mut Incomplete)
            ),
            Ok(CaptureReview::Located(PanelProposal::Missing(
                ProfileMiss::Unmatched(LocateMiss::NotLocated)
            )))
        ));
    }
    let correct = |ticket| {
        request(
            ticket,
            CaptureInspection::Correct(ManualPanels::new(
                [[6, 1], [10, 1], [11, 8], [5, 8]],
                [[0, 1], [3, 1], [3, 6], [0, 6]],
                2,
            )),
        )
    };
    screenshot(&source, 128)?;
    assert!(matches!(
        api::inspect_capture(source_for(&mut store), correct(3), None),
        Err(CaptureReviewFailure::Changed)
    ));
    screenshot(&source, 127)?;
    let Ok(CaptureReview::Corrected(pair)) =
        api::inspect_capture(source_for(&mut store), correct(4), None)
    else {
        panic!("expected masked panels for the original screenshot")
    };
    assert!(pair.requires_privacy_confirmation());
    assert_eq!(pair.shop().raster().argb().first(), Some(&0xff00_0000));
    assert_eq!(pair.location().raster().argb().last(), Some(&0xff7f_7f7f));
    fs::rename(&source, root.join("renamed.jpg"))?;
    let other = CaptureRequest {
        id: CaptureId::from_sha256([0; 32]),
        ..correct(5)
    };
    assert!(matches!(
        api::inspect_capture(source_for(&mut store), other, None),
        Err(CaptureReviewFailure::Changed)
    ));
    assert!(matches!(
        api::inspect_capture(source_for(&mut store), correct(6), None),
        Err(CaptureReviewFailure::Source)
    ));
    let mut restored = Vec::new();
    store
        .restore_captures(|capture| {
            restored.push((capture.origin(), capture.assignment()));
            Ok(())
        })
        .map_err(io::Error::other)?;
    assert_eq!(restored, [(first.origin(), first.assignment())]);
    assert_eq!(first.origin().time.source(), CaptureTimeSource::FileName);
    assert_eq!(
        first.origin().time.timestamp(),
        Timestamp::from_seconds(CAPTURE_SECONDS)
    );
    Ok(())
}
