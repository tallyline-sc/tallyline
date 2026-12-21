// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local panel review bound to the registered contents of one imported screenshot.

use tallyline_adapter_files::api as files;
use tallyline_adapter_files::api::model::PanelSourceError;
use tallyline_adapter_storage::api::model::ReviewSource;
use tallyline_ui::api::model::{
    CaptureInspection, CaptureRequest, CaptureReview, CaptureReviewFailure,
};
use tallyline_workflows::api::{self, TextDetector};

/// Locates panels or previews a masked correction without modifying the queue.
///
/// # Errors
/// Refuses unavailable or changed captures, failed searches and invalid selections.
pub fn inspect_capture(
    file: ReviewSource,
    request: CaptureRequest,
    detector: Option<&mut dyn TextDetector>,
) -> Result<CaptureReview, CaptureReviewFailure> {
    let observation = file.observation();
    if observation.id != request.id {
        return Err(CaptureReviewFailure::Changed);
    }
    let image =
        files::read_panel_source(observation.path, request.id).map_err(|error| match error {
            PanelSourceError::Input(_) => CaptureReviewFailure::Source,
            PanelSourceError::Changed => CaptureReviewFailure::Changed,
        })?;
    match request.operation {
        CaptureInspection::Locate => {
            let detector = detector.ok_or(CaptureReviewFailure::Unavailable)?;
            api::locate_for_review(&image, detector)
                .map(CaptureReview::Located)
                .map_err(|_| CaptureReviewFailure::Reader)
        }
        CaptureInspection::Correct(selection) => selection
            .preview(&image)
            .map(Box::new)
            .map(CaptureReview::Corrected)
            .map_err(CaptureReviewFailure::Selection),
    }
}
