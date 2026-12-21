// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! An explicit local inspection of one admitted image, without a path or a Report.

use crate::inspection_ticket::InspectionTicket;
use tallyline_shared_kernel::api::model::CaptureId;
use tallyline_workflows::api::model::{ManualPanels, PanelProposal, PanelRefusal, PreparedPanels};

/// One action on the original registered bytes.
#[derive(Clone, Copy)]
pub struct CaptureRequest {
    /// Correlates the response with this operation.
    pub ticket: InspectionTicket,
    /// Expected digest of the original encoded capture.
    pub id: CaptureId,
    /// The work explicitly selected for this image.
    pub operation: CaptureInspection,
}

/// A local frame search or a user-supplied correction.
#[derive(Clone, Copy)]
pub enum CaptureInspection {
    /// Find unconfirmed outlines using the local reader.
    Locate,
    /// Prepare two masked previews using the edited corners and header.
    Correct(ManualPanels),
}

/// A path-free outcome that cannot approve an attachment.
#[derive(Debug)]
pub enum CaptureReview {
    /// Unconfirmed outlines or a completed search without a fit.
    Located(PanelProposal),
    /// The masked pair sampled from the original capture.
    Corrected(Box<PreparedPanels>),
}

/// A closed refusal without the original name or detector output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureReviewFailure {
    /// The image is no longer ready for inspection in the queue.
    NotReady,
    /// The original file has been replaced.
    Changed,
    /// The source cannot be reopened at full size.
    Source,
    /// The detector could not complete its pass.
    Reader,
    /// The supplied corners or privacy boundary are unsuitable.
    Selection(PanelRefusal),
    /// The worker did not accept the request.
    Unavailable,
}
