// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit private attachment commands and stale-result filtering.

use std::fmt;
use tallyline_reporting::api::AttachmentEdit;
use tallyline_reporting::api::model::{AttachmentRegion, ReportId};
use tallyline_submission::api::model::{AccountState, ScreenshotPolicy, StorageFailure};
use tallyline_workflows::api::{
    ManualAttachmentBlock, ManualAttachmentFailure, ManualAttachmentPreview, WorkingCopyFailure,
};

/// One explicit attachment request bound to the version visible in the editor.
#[derive(Clone, Debug)]
pub struct ManualAttachmentCommand {
    /// Report selected by the user.
    pub id: ReportId,
    /// Version shown when the command was requested.
    pub expected: u64,
    /// Local work or explicit evidence decision.
    pub action: ManualAttachmentAction,
}
/// Local actions never submit data or start an automatic import.
#[derive(Clone)]
pub enum ManualAttachmentAction {
    /// Read one explicitly selected local source and prepare only its selected rectangle.
    Prepare {
        /// User-supplied local filename; never persisted in Report metadata.
        source: String,
        /// Explicit source-pixel rectangle excluding the terminal header.
        region: AttachmentRegion,
    },
    /// Save only this reviewed private region and bind it to the current Report.
    ConfirmPreview(ManualAttachmentPreview),
    /// Approve exactly the displayed part of a private preview.
    ConfirmCrop {
        /// Full parent from the current Draft.
        preview: ManualAttachmentPreview,
        /// Visible pixel rectangle relative to the parent.
        region: AttachmentRegion,
    },
    /// Persist a time decision or remove/change the current evidence.
    Edit(AttachmentEdit),
    /// Restore and view only the durable private crop.
    View,
    /// Read current account policy and validate current durable evidence.
    RefreshPolicy(AccountState),
    /// Explicitly clear only the accepted account's requirement memory.
    TryWithoutScreenshot(AccountState),
}

impl fmt::Debug for ManualAttachmentAction {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Prepare { .. } => "Prepare",
            Self::ConfirmPreview(_) => "ConfirmPreview",
            Self::ConfirmCrop { .. } => "ConfirmCrop",
            Self::Edit(_) => "Edit",
            Self::View => "View",
            Self::RefreshPolicy(_) => "RefreshPolicy",
            Self::TryWithoutScreenshot(_) => "TryWithoutScreenshot",
        })
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum PreviewSource {
    #[default]
    Initial,
    Hidden,
    File,
    Saved,
}

#[derive(Default)]
pub(crate) struct AttachmentEditor {
    preview_source: PreviewSource,
    edited: bool,
    pub(crate) crop: crate::attachment_crop::CropEditor,
    pub(crate) source: String,
    pub(crate) rectangle: [u32; 4],
    pub(crate) time: String,
    pub(crate) invalid_time: bool,
    pub(crate) preview: Option<ManualAttachmentPreview>,
    pub(crate) preview_report: Option<ReportId>,
    pub(crate) image: Option<crate::attachment_image::AttachmentImage>,
    pub(crate) policy: Option<(AccountState, Result<ScreenshotPolicy, StorageFailure>)>,
    pub(crate) readiness: Option<Result<(), ManualAttachmentBlock>>,
    pub(crate) failure: Option<ManualAttachmentFailure>,
}
impl AttachmentEditor {
    pub(crate) fn selection_edited(&self) -> bool {
        self.edited
    }

    pub(crate) fn discard_selection(&mut self) {
        self.source.clear();
        self.rectangle = [0; 4];
        self.edited = false;
        self.preview_source = PreviewSource::Hidden;
        self.failure = None;
    }

    pub(crate) fn source_changed(&mut self) {
        self.edited = true;
        self.preview_source = PreviewSource::Hidden;
        self.failure = None;
        self.discard_pixels();
    }

    pub(crate) fn request(&mut self, action: &ManualAttachmentAction) {
        self.preview_source = match action {
            ManualAttachmentAction::Prepare { .. } => {
                self.source_changed();
                PreviewSource::File
            }
            ManualAttachmentAction::View => PreviewSource::Saved,
            ManualAttachmentAction::ConfirmPreview(_)
            | ManualAttachmentAction::ConfirmCrop { .. }
            | ManualAttachmentAction::Edit(_)
            | ManualAttachmentAction::RefreshPolicy(_)
            | ManualAttachmentAction::TryWithoutScreenshot(_) => PreviewSource::Hidden,
        };
    }

    fn discard_pixels(&mut self) {
        self.crop = Default::default();
        self.preview = None;
        self.image = None;
        self.preview_report = None;
        self.readiness = None;
    }

    pub(crate) fn clear_preview(&mut self) {
        self.discard_selection();
        self.time.clear();
        self.invalid_time = false;
        self.discard_pixels();
    }
}
impl crate::manual_editor::ManualEditor {
    /// Returns the currently displayed private region, with no original screenshot or file reference.
    #[must_use]
    pub fn attachment_preview(&self) -> Option<&ManualAttachmentPreview> {
        self.attachment.preview.as_ref()
    }
    pub(crate) fn preview_received(
        &mut self,
        id: ReportId,
        expected: u64,
        preview: ManualAttachmentPreview,
    ) {
        if self.selected != Some(id) {
            self.finish_attachment_request(id, expected);
            return;
        }
        let source = self.attachment.preview_source;
        if source == PreviewSource::Hidden {
            return;
        }
        if self.selected().is_some_and(|report| {
            report.id() == id
                && report.version() == expected
                && report
                    .attachment()
                    .is_some_and(|value| value.binding() == preview.binding())
        }) {
            self.finish_attachment_request(id, expected);
            if source == PreviewSource::Saved {
                self.attachment.source.clear();
            }
            self.attachment.preview_source = PreviewSource::Hidden;
            self.attachment.edited = false;
            self.attachment.rectangle = preview.binding().region().rectangle();
            self.attachment.invalid_time = false;
            self.attachment.time = self
                .selected()
                .map(|report| report.observed_at().seconds().to_string())
                .unwrap_or_default();
            self.attachment.crop = Default::default();
            self.attachment.preview = Some(preview);
            self.attachment.preview_report = Some(id);
            self.attachment.image = None;
            self.attachment.failure = None;
        }
    }
    pub(crate) fn attachment_status(
        &mut self,
        id: ReportId,
        expected: u64,
        account: AccountState,
        policy: Result<ScreenshotPolicy, StorageFailure>,
        readiness: Result<(), ManualAttachmentBlock>,
    ) {
        self.finish_attachment_request(id, expected);
        if self
            .selected()
            .is_some_and(|report| report.id() == id && report.version() == expected)
        {
            self.attachment.policy = Some((account, policy));
            self.attachment.readiness = Some(readiness);
            self.attachment.failure = None;
        }
    }
    pub(crate) fn attachment_failed(
        &mut self,
        id: ReportId,
        expected: u64,
        failure: ManualAttachmentFailure,
    ) {
        let pending = self.finish_attachment_request(id, expected);
        if self
            .selected()
            .is_some_and(|report| report.id() == id && (pending || report.version() == expected))
        {
            self.attachment.preview_source = PreviewSource::Hidden;
            self.attachment.readiness = None;
            if failure == ManualAttachmentFailure::WorkingCopy(WorkingCopyFailure::MissingOrChanged)
                && self.attachment.crop.active()
            {
                self.attachment.crop.repair();
            }
            self.attachment.failure = Some(failure);
        }
    }
}
