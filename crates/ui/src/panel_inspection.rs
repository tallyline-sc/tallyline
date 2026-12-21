// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Request identity and passive replies for local panel inspection.

use crate::attachment_image::AttachmentImage;
use crate::attachment_viewport::Viewport;
use crate::inspection_ticket::{InspectionSequence, InspectionTicket};
use crate::panel_reading::PanelReadings;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use tallyline_workflows::api::ManualAttachmentFailure;
use tallyline_workflows::api::model::{ManualPanels, PanelRefusal, PreparedPanels};

/// One explicit local inspection, independent of any Draft or attachment.
#[derive(Clone)]
pub struct PanelInspection {
    pub(crate) ticket: InspectionTicket,
    path: PathBuf,
    selection: ManualPanels,
}

impl PanelInspection {
    /// Binds a session ticket to the displayed file and outlines.
    #[must_use]
    pub const fn new(ticket: InspectionTicket, path: PathBuf, selection: ManualPanels) -> Self {
        Self {
            ticket,
            path,
            selection,
        }
    }

    /// Transfers the request to the local image worker.
    #[must_use]
    pub fn into_parts(self) -> (InspectionTicket, PathBuf, ManualPanels) {
        (self.ticket, self.path, self.selection)
    }
}

impl fmt::Debug for PanelInspection {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("PanelInspection")
            .field("ticket", &self.ticket)
            .finish_non_exhaustive()
    }
}

/// A path-free refusal of a local inspection.
#[derive(Clone, Copy, Debug)]
pub enum InspectionFailure {
    /// The registered source no longer matches its content identity.
    OriginalChanged,
    /// The registered source cannot be reopened at full size.
    OriginalMissing,
    /// The selected file cannot be used at source scale.
    Source(ManualAttachmentFailure),
    /// The pair cannot be rectified safely.
    Selection(PanelRefusal),
    /// The worker could not accept this request.
    Unavailable,
}

pub(crate) type InspectionResult = Result<Box<PreparedPanels>, InspectionFailure>;

#[derive(Default)]
pub(crate) struct Inspector {
    pub(crate) form: Option<CornerForm>,
    pub(crate) focus_button: bool,
    pub(crate) sequence: InspectionSequence,
}

impl Inspector {
    pub(crate) fn active(&self) -> bool {
        self.form.is_some()
    }

    pub(crate) fn clear_hints(&mut self) {
        if let Some(form) = &mut self.form {
            form.readings.location = Default::default();
        }
    }

    pub(crate) fn receive(&mut self, ticket: InspectionTicket, result: InspectionResult) {
        if let Some(form) = &mut self.form
            && form.pending == Some(ticket)
        {
            form.pending = None;
            form.result = Some(result.map(Arc::from));
        }
    }
}

#[derive(Default)]
pub(crate) struct CornerForm {
    pub(crate) source: String,
    pub(crate) header: String,
    pub(crate) shop: [[String; 2]; 4],
    pub(crate) location: [[String; 2]; 4],
    pub(crate) focus_file: bool,
    pub(crate) focus_header: bool,
    pub(crate) pending: Option<InspectionTicket>,
    pub(crate) discard_shown: bool,
    pub(crate) result: Option<Result<Arc<PreparedPanels>, InspectionFailure>>,
    pub(crate) readings: PanelReadings,
    pub(crate) views: [PanelView; 2],
}

impl CornerForm {
    pub(crate) fn begin(
        &mut self,
        sequence: &mut InspectionSequence,
    ) -> Option<(InspectionTicket, ManualPanels)> {
        let selection = self.selection()?;
        self.clear_result();
        let Some(ticket) = sequence.next() else {
            self.result = Some(Err(InspectionFailure::Unavailable));
            return None;
        };
        self.pending = Some(ticket);
        Some((ticket, selection))
    }

    pub(crate) fn selection(&self) -> Option<ManualPanels> {
        Some(ManualPanels::new(
            parse_outline(&self.shop)?,
            parse_outline(&self.location)?,
            pixel(&self.header).filter(|y| *y > 0)?,
        ))
    }

    pub(crate) fn clear_result(&mut self) {
        self.result = None;
        self.readings = Default::default();
        self.views = Default::default();
    }
}

#[derive(Default)]
pub(crate) struct PanelView {
    pub(crate) image: Option<Arc<AttachmentImage>>,
    pub(crate) viewport: Viewport,
}

pub(crate) const MAX_DIGITS: usize = u32::MAX.ilog10() as usize + 1;

pub(crate) fn pixel(raw: &str) -> Option<u32> {
    if raw.len() > MAX_DIGITS || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

fn parse_outline(raw: &[[String; 2]; 4]) -> Option<[[u32; 2]; 4]> {
    let mut outline = [[0; 2]; 4];
    for (point, [x, y]) in outline.iter_mut().zip(raw) {
        *point = [pixel(x)?, pixel(y)?];
    }
    Some(outline)
}
