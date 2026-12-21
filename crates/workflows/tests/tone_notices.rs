// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Queue notices from measured capture evidence.

use std::num::NonZeroUsize;
use std::time::Duration;
use tallyline_capture::api::model::{CaptureOrigin, CaptureTime, CaptureTimeSettings, FileArrival};
use tallyline_recognition::api as recognition;
use tallyline_recognition::api::model::{
    GeometryProvenance, PanelGeometry, PanelLimits, SuppliedPanels, ToneEvidence, ToneLimits,
    ToneProfile, ToneRegion,
};
use tallyline_shared_kernel::api::model::{CaptureId, FolderLocation, ImageRaster, Timestamp};
use tallyline_workflows::api::ToneNoticeSession;
use tallyline_workflows::api::model::{QueueTone, ToneNotice, ToneSource};

fn sample(background: u32, highlight: u32, strokes: usize) -> Result<ToneEvidence, &'static str> {
    let mut pixels = vec![background; 22 * 12];
    pixels
        .get_mut(44..54)
        .ok_or("highlight range")?
        .fill(highlight);
    let source = ImageRaster::new(22, 12, pixels).map_err(|_| "raster")?;
    let panel = |left: f64, right: f64| PanelGeometry {
        corners: [[left, 2.], [right, 2.], [right, 12.], [left, 12.]],
        output: [10, 10],
    };
    let geometry = SuppliedPanels {
        shop: panel(0., 10.),
        location: panel(12., 22.),
        header: [[0., 0.], [22., 0.], [22., 1.], [0., 1.]],
        provenance: GeometryProvenance::Manual,
    };
    let panels = recognition::prepare_panels(&source, &geometry, PanelLimits::default())
        .map_err(|_| "panels")?;
    let region = ToneRegion {
        columns: 0..10,
        rows: 0..10,
    };
    let mut mask = [false; 100];
    mask.get_mut(..strokes).ok_or("stroke range")?.fill(true);
    recognition::measure_tone(panels.shop(), &region, &mask).ok_or("tone evidence")
}

fn profile() -> Result<ToneProfile, &'static str> {
    let baseline = sample(0xff80_2020, 0xffff_ffff, 40)?;
    let limits = ToneLimits {
        raised_black: 65,
        compressed_range: 100,
        reduced_white: 180,
        saturation_retained_per_mille: 500,
        excess_clipping_per_mille: 150,
        minimum_strokes: 20,
    };
    ToneProfile::from_reference(baseline, limits).ok_or("invalid reference")
}

fn folder(name: &str) -> Result<ToneSource, &'static str> {
    FolderLocation::from_resolved(name.into(), name.into())
        .map(ToneSource::Folder)
        .ok_or("invalid folder")
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_findings__three_low_contrast_captures_from_one_folder_raise_one_notice()
-> Result<(), &'static str> {
    let profile = profile()?;
    let washed = profile.assess(sample(0xff55_5555, 0xffff_ffff, 40)?);
    let suspected = profile.assess(sample(0xff41_4141, 0xffb4_b4b4, 40)?);
    assert_ne!(washed.low_contrast(), suspected.low_contrast());
    assert_eq!(washed.cap_numeric_confidence(0.98), Some(0.75));
    let first = folder("private-a")?;
    let other = folder("private-b")?;
    let session = ToneNoticeSession::default()
        .observe(
            &first,
            Timestamp::from_seconds(1),
            &[washed, washed, washed],
        )
        .observe(&first, Timestamp::from_seconds(2), &[suspected])
        .observe(&other, Timestamp::from_seconds(3), &[washed]);
    assert_eq!(session.notice(&first), None);
    assert_eq!(session.notice(&other), None);
    let session = session.observe(&first, Timestamp::from_seconds(4), &[washed]);
    assert_eq!(session.notice(&first), Some(ToneNotice::LowContrast));
    assert_eq!(session.notice(&other), None);
    assert!(!format!("{first:?}").contains("private-a"));
    Ok(())
}

#[test]
fn clipping_and_low_contrast_have_independent_runs_and_a_single_notice() -> Result<(), &'static str>
{
    let profile = profile()?;
    let washed = profile.assess(sample(0xff55_5555, 0xffff_ffff, 40)?);
    let clipped = profile.assess(sample(0xff80_2020, 0xffff_ffff, 20)?);
    let both = profile.assess(sample(0xff55_5555, 0xffff_ffff, 20)?);
    let normal = profile.assess(sample(0xff80_2020, 0xffff_ffff, 40)?);
    assert_eq!(clipped.cap_numeric_confidence(0.9), Some(0.75));
    assert_eq!(normal.cap_numeric_confidence(0.9), Some(0.9));
    let drag = ToneSource::Drop;
    let paste = ToneSource::Clipboard;
    let session = ToneNoticeSession::default()
        .observe(&drag, Timestamp::from_seconds(1), &[washed])
        .observe(&drag, Timestamp::from_seconds(2), &[both])
        .observe(&paste, Timestamp::from_seconds(3), &[clipped])
        .observe(&drag, Timestamp::from_seconds(4), &[normal])
        .observe(&paste, Timestamp::from_seconds(5), &[both])
        .observe(&drag, Timestamp::from_seconds(6), &[washed, clipped]);
    assert_eq!(session.notice(&drag), None);
    assert_eq!(session.notice(&paste), None);
    let session = session
        .observe(&paste, Timestamp::from_seconds(7), &[clipped])
        .observe(&drag, Timestamp::from_seconds(8), &[both])
        .observe(&drag, Timestamp::from_seconds(9), &[both]);
    assert_eq!(session.notice(&paste), Some(ToneNotice::ClippedHighlights));
    assert_eq!(session.notice(&drag), Some(ToneNotice::Both));
    let session = session
        .observe(&paste, Timestamp::from_seconds(10), &[])
        .observe(&paste, Timestamp::from_seconds(11), &[washed])
        .observe(&paste, Timestamp::from_seconds(12), &[washed])
        .observe(&paste, Timestamp::from_seconds(13), &[washed]);
    assert_eq!(session.notice(&paste), Some(ToneNotice::ClippedHighlights));
    assert_eq!(
        session.into_notices(),
        [
            (paste, ToneNotice::ClippedHighlights),
            (drag, ToneNotice::Both)
        ]
    );
    Ok(())
}

#[test]
fn the_capture_session_spans_sources_and_resets_after_a_gap_or_reversed_time()
-> Result<(), &'static str> {
    let washed = profile()?.assess(sample(0xff55_5555, 0xffff_ffff, 40)?);
    let drag = ToneSource::Drop;
    let paste = ToneSource::Clipboard;
    let session = ToneNoticeSession::default()
        .observe(&drag, Timestamp::from_seconds(1), &[washed])
        .observe(&drag, Timestamp::from_seconds(2), &[washed])
        .observe(&paste, Timestamp::from_seconds(3602), &[])
        .observe(&drag, Timestamp::from_seconds(7202), &[washed]);
    assert_eq!(session.notice(&drag), Some(ToneNotice::LowContrast));
    let session = session.observe(&paste, Timestamp::from_millis(10_802_001), &[washed]);
    assert_eq!(session.notice(&drag), None);
    let session = session
        .observe(&paste, Timestamp::from_seconds(10_803), &[washed])
        .observe(&paste, Timestamp::from_seconds(10_804), &[washed]);
    assert_eq!(session.notice(&paste), Some(ToneNotice::LowContrast));
    let session = session.observe(&drag, Timestamp::from_seconds(10_803), &[washed]);
    assert_eq!(session.notice(&paste), None);
    assert_eq!(session.notice(&drag), None);
    Ok(())
}

#[test]
fn hiding_one_source_survives_the_session_gap_and_preserves_every_numeric_cap()
-> Result<(), &'static str> {
    let drag = ToneSource::Drop;
    let paste = ToneSource::Clipboard;
    let washed = profile()?.assess(sample(0xff55_5555, 0xffff_ffff, 40)?);
    let session =
        ToneNoticeSession::new(NonZeroUsize::new(2).ok_or("count")?, Duration::from_secs(5))
            .observe(&drag, Timestamp::from_seconds(1), &[washed])
            .observe(&drag, Timestamp::from_seconds(6), &[washed]);
    assert_eq!(session.notice(&drag), Some(ToneNotice::LowContrast));
    let session = session.dismiss(&drag);
    assert_eq!(session.notice(&drag), None);
    let session = session
        .observe(&drag, Timestamp::from_seconds(12), &[washed])
        .observe(&paste, Timestamp::from_seconds(13), &[washed])
        .observe(&drag, Timestamp::from_seconds(14), &[washed])
        .observe(&paste, Timestamp::from_seconds(15), &[washed]);
    assert_eq!(session.notice(&drag), None);
    assert_eq!(session.notice(&paste), Some(ToneNotice::LowContrast));
    assert!(session.dismissed(&drag));
    assert!(!session.dismissed(&paste));
    assert_eq!(session.into_notices(), [(paste, ToneNotice::LowContrast)]);
    assert_eq!(washed.cap_numeric_confidence(0.98), Some(0.75));
    Ok(())
}

fn origin(id: u8, seconds: u64) -> CaptureOrigin {
    CaptureOrigin {
        id: CaptureId::from_sha256([id; 32]),
        time: CaptureTime::from_resolution(
            None,
            Timestamp::from_seconds(seconds),
            FileArrival::Imported,
            CaptureTimeSettings::default(),
        ),
    }
}

#[test]
fn the_queue_uses_capture_time_and_one_vote_per_image_before_counting_runs()
-> Result<(), &'static str> {
    let source = folder("private")?;
    let washed = [profile()?.assess(sample(0xff55_5555, 0xffff_ffff, 40)?)];
    let row = |id, time| QueueTone::new(origin(id, time), &source, &washed);
    let late_normal = QueueTone::new(origin(4, 2), &source, &[]);
    let evidence = [row(3, 4), row(2, 3), row(1, 1), row(3, 5), late_normal];
    let session = ToneNoticeSession::default().for_queue(&evidence);
    assert_eq!(session.notice(&source), None);
    let session = session.for_queue(&evidence);
    assert_eq!(session.notice(&source), None);
    let session = session.for_queue(&[row(1, 1), row(2, 1), row(3, 1)]);
    assert_eq!(session.notice(&source), Some(ToneNotice::LowContrast));
    let session = session.for_queue(&[row(2, 1)]);
    assert_eq!(session.notice(&source), None);
    Ok(())
}
