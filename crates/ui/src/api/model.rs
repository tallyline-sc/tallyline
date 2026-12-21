// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commands and results exchanged with the desktop shell.

pub use crate::background_failure::BackgroundFailure;
pub use crate::capture_inspection::{
    CaptureInspection, CaptureRequest, CaptureReview, CaptureReviewFailure,
};
pub use crate::catalogue::{InvalidSetting, TemplateIssue};
pub use crate::fan_kit::{FAN_KIT_LOGO_ALT_TEXT, FAN_KIT_LOGO_TEXTURE_NAME, LegalPlacement};
pub use crate::folder_preview::access::{FolderAccess, FolderCheck};
pub use crate::folder_preview::imports::{ImportRequest, ImportSelection};
pub use crate::folder_preview::retry_review::{RetryFile, RetryLookup, RetryResult};
pub use crate::folder_preview::{FolderEstimate, FolderFailure, FolderRequest, FolderTicket};
pub use crate::group_review::QueueReview;
pub use crate::local_command::LocalCommand;
pub use crate::location_check::LocationCheck;
pub use crate::ocr_browser::OcrDecisionRequest;
pub use crate::ocr_comparison::{OcrComparison, OcrResults};
pub use crate::ocr_merge::{OcrCombineRequest, OcrMergeRequest, OcrOrderRequest};
pub use crate::ocr_panels::OcrPanelRequest;
pub use crate::ocr_save::{OcrSaveAction, OcrSaveOutcome, OcrSaveRequest};
pub use crate::ocr_split::OcrSplitRequest;
pub use crate::shell_content::import_status::{ImportIssue, ImportState, ImportSummary};
pub use crate::shop_check::ShopCheck;
pub use crate::shop_comparison::ShopGroupCheck;
pub use crate::shop_terminal::ShopTerminalCheck;
pub use crate::state::{BackgroundEvent, CaptureChoiceError, SettingsCommand, UserAction, View};

pub use crate::activation::WindowCommand;
pub use crate::fonts::FontFiles;
pub use crate::gallery_controls::{GalleryOptions, GalleryScene};
pub use crate::game_witness::GameWitnessView;
pub use crate::legal_views::AboutAction;
pub use crate::licences::CopyrightInformation;
pub use crate::licences::{
    LicenceCatalogue, LicenceCatalogueError, LicenceComponent, LicenceNotice,
};

pub use crate::inspection_ticket::InspectionTicket;
pub use crate::manual_editor::{ManualCommand, ManualEditRequestId, ManualEditor};
pub use crate::panel_inspection::{InspectionFailure, PanelInspection};
pub use crate::reference_browser::{ReferenceBrowser, ReferenceCommand, ReferenceDiagnostic};

pub use crate::attachment_editor::{ManualAttachmentAction, ManualAttachmentCommand};

pub use crate::credentials::{CredentialCommand, CredentialSetup};
pub use crate::manual_review::{
    ManualReviewAction, ManualReviewCommand, ManualReviewState, ReviewDirection,
};

pub use crate::build_presentation::BuildPresentation;

pub use crate::submission_queue::{QueueCommand, SubmissionQueue, WithdrawalSnapshot};

pub use crate::submission_control::{
    SubmissionControl, SubmissionFeedback, SubmissionIntent, SubmissionUpdate,
};

pub use crate::resolution_queue_action::ResolutionQueueAction;
