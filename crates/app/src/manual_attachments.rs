// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local attachment workflow composition on the bounded manual worker.

use std::path::PathBuf;
use tallyline_adapter_files::api::model::{
    AttachmentImageError, AttachmentPreview, Encoding, ImageIntakeSettings, SetAsideReason,
};
use tallyline_adapter_files::api::{
    ManualWorkingCopies, prepare_manual_attachment_file, restore_manual_attachment,
};
use tallyline_reporting::api::model::Report;
use tallyline_reporting::api::{
    AttachmentEdit, ReportRepository, ReportingApplication, RepositoryError,
};
use tallyline_shared_kernel::api::Clock;
use tallyline_submission::api::ScreenshotPolicyApplication;
use tallyline_ui::api::model::{
    BackgroundEvent, InspectionFailure, ManualAttachmentAction, ManualAttachmentCommand,
    PanelInspection,
};
use tallyline_workflows::api::{
    self, ManualAttachmentFailure, ManualAttachmentInputFailure, ManualAttachmentPreview,
    WorkingCopyFailure, manual_attachment_readiness,
};

/// Local application data location for confirmed private crops and account policy.
pub struct ManualAttachmentStorage {
    data: PathBuf,
}
impl ManualAttachmentStorage {
    /// Retains the documented application data directory; operations refuse a relative location.
    #[must_use]
    pub const fn new(data: PathBuf) -> Self {
        Self { data }
    }
}
pub(crate) fn execute<R: ReportRepository, C: Clock>(
    application: &mut ReportingApplication<R, C>,
    command: ManualAttachmentCommand,
    storage: Option<&ManualAttachmentStorage>,
) -> Result<BackgroundEvent, ManualAttachmentFailure> {
    let storage = storage.filter(|storage| storage.data.is_absolute()).ok_or(
        ManualAttachmentFailure::WorkingCopy(WorkingCopyFailure::Unavailable),
    )?;
    let report = application
        .draft(command.id)
        .map_err(ManualAttachmentFailure::Report)?
        .ok_or(ManualAttachmentFailure::Report(RepositoryError::Invalid))?;
    if report.version() != command.expected {
        return Err(ManualAttachmentFailure::Report(RepositoryError::Conflict));
    }
    let copies = || {
        ManualWorkingCopies::new(storage.data.join("manual-attachments"))
            .map_err(ManualAttachmentFailure::WorkingCopy)
    };
    let id = report.id();
    let expected = report.version();
    let clear = matches!(
        command.action,
        ManualAttachmentAction::TryWithoutScreenshot(_)
    );
    match command.action {
        ManualAttachmentAction::Prepare { source, region } => {
            let input = prepare_manual_attachment_file(
                std::path::Path::new(&source),
                region,
                &ImageIntakeSettings::default(),
            )
            .map_err(input_failure)?;
            let preview = review_preview(input)?;
            let report = application
                .edit_attachment(
                    id,
                    expected,
                    AttachmentEdit::Select(preview.binding(), preview.time()),
                )
                .map_err(ManualAttachmentFailure::Report)?;
            Ok(BackgroundEvent::AttachmentPreview {
                id,
                expected,
                saved: (report.version() != expected).then(|| Box::new(report)),
                preview,
            })
        }
        ManualAttachmentAction::ConfirmCrop { preview, region } => {
            api::confirm_manual_crop(application, &mut copies()?, id, expected, &preview, region)
                .map(saved_draft)
        }
        ManualAttachmentAction::ConfirmPreview(preview) => {
            api::confirm_manual_attachment(application, &mut copies()?, id, expected, &preview)
                .map(saved_draft)
        }
        ManualAttachmentAction::Edit(edit) => application
            .edit_attachment(id, expected, edit)
            .map(saved_draft)
            .map_err(ManualAttachmentFailure::Report),
        ManualAttachmentAction::View => {
            let input = restore_manual_attachment(&report, &mut copies()?)
                .map_err(ManualAttachmentFailure::WorkingCopy)?;
            Ok(BackgroundEvent::AttachmentPreview {
                id,
                expected,
                saved: None,
                preview: review_preview(input)?,
            })
        }
        ManualAttachmentAction::RefreshPolicy(account)
        | ManualAttachmentAction::TryWithoutScreenshot(account) => {
            let policy = tallyline_adapter_storage::api::SqliteReferenceCache::open(
                storage.data.join("tallyline.db"),
            )
            .map(|store| {
                let mut application = ScreenshotPolicyApplication::new(store);
                if clear {
                    application.try_without_screenshot(&account)?;
                }
                application.current(&account)
            })
            .unwrap_or(Err(
                tallyline_submission::api::model::StorageFailure::Unavailable,
            ));
            let readiness = match copies() {
                Ok(mut copies) => manual_attachment_readiness(&report, policy, &mut copies),
                Err(_) => Err(
                    tallyline_workflows::api::ManualAttachmentBlock::WorkingCopyMissingOrChanged,
                ),
            };
            Ok(BackgroundEvent::AttachmentStatus {
                id,
                expected,
                account,
                policy,
                readiness,
            })
        }
    }
}

pub(crate) fn inspect(request: PanelInspection) -> BackgroundEvent {
    use tallyline_adapter_files::api::model::PanelFileError;
    let (ticket, path, selection) = request.into_parts();
    let result = tallyline_adapter_files::api::prepare_manual_panel_file(&path, selection)
        .map(Box::new)
        .map_err(|error| match error {
            PanelFileError::Input(error) => InspectionFailure::Source(input_failure(error)),
            PanelFileError::Selection(reason) => InspectionFailure::Selection(reason),
        });
    BackgroundEvent::PanelsInspected { ticket, result }
}

fn saved_draft(report: Report) -> BackgroundEvent {
    BackgroundEvent::ReportsLoaded {
        reports: vec![report],
        selected: None,
    }
}

fn review_preview(
    preview: AttachmentPreview,
) -> Result<ManualAttachmentPreview, ManualAttachmentFailure> {
    ManualAttachmentPreview::new(preview.binding(), preview.time(), preview.into_raster())
        .map_err(ManualAttachmentFailure::WorkingCopy)
}

fn input_failure(error: AttachmentImageError) -> ManualAttachmentFailure {
    let failure = match error {
        AttachmentImageError::FileUnavailable => ManualAttachmentInputFailure::Unavailable,
        AttachmentImageError::ReducedSource => ManualAttachmentInputFailure::SourceReduced,
        AttachmentImageError::InvalidRegion | AttachmentImageError::Unconfirmed => {
            ManualAttachmentInputFailure::InvalidRegion
        }
        AttachmentImageError::EncodingLimit => ManualAttachmentInputFailure::EncodingLimit,
        AttachmentImageError::UnsupportedImage(reason) => match reason {
            SetAsideReason::HdrFormat(_)
            | SetAsideReason::HdrOrUnsupportedEncoding(Encoding::CicpHdr { .. }) => {
                ManualAttachmentInputFailure::Hdr
            }
            SetAsideReason::HeaderTooLarge
            | SetAsideReason::MemoryLimit
            | SetAsideReason::TooManyPixels
            | SetAsideReason::ProfileTooLarge
            | SetAsideReason::FileTooLarge => ManualAttachmentInputFailure::InputLimit,
            SetAsideReason::HdrOrUnsupportedEncoding(_) | SetAsideReason::UnsupportedFormat => {
                ManualAttachmentInputFailure::Unsupported
            }
            SetAsideReason::DecodeFailed(_) | SetAsideReason::FileUnreadable(_) => {
                ManualAttachmentInputFailure::Unavailable
            }
        },
    };
    ManualAttachmentFailure::Input(failure)
}
