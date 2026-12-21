// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Report identities, scan groups and immutable read models.

pub use crate::report::{
    FieldOrigin, InvalidReport, Report, ReportKey, ReportRow, StoredReport, StoredRow,
};

pub use tallyline_shared_kernel::api::model::{ReportId, ReportType, RowId};

pub use crate::assessment::{Deviation, StatusAssessment};
pub use crate::attachment::{
    AttachmentBinding, AttachmentBlock, AttachmentRegion, AttachmentTime, ImageHash,
    ManualAttachment, StoredAttachment,
};
pub use crate::cargo_deviation::CargoDeviation;
pub use crate::cargo_review::{CargoRefusal, CargoRowReview};
pub use crate::confirmation::StatusConfirmation;
pub use crate::manual_review::{ManualReview, ManualReviewSummary, ReviewField};
pub use crate::missing_review::{MissingDecisions, MissingRecheck, MissingRefusal};
pub use crate::price_assessment::{AssessmentUnavailable, PriceAssessment};
pub use crate::price_confirmation::{PriceConfirmation, StoredPriceDecision};
pub use crate::report_group::{
    GroupDestination, GroupSplit, GroupingError, ReportGroup, ReportMembership,
};
pub use crate::report_grouper::{GroupingWindow, InvalidGroupingWindow};
pub use crate::scan_for_grouping::ScanForGrouping;
pub use crate::stock_assessment::StockAssessment;
pub use tallyline_reference_data::api::model::PriceReferenceSource;

pub use crate::stock_confirmation::{StockConfirmation, StoredStockDecision};

pub use crate::stock_settings::{InvalidStockSettings, StockSettings};

pub use crate::numeric_readiness::NumericBlock;

pub use crate::report::{
    FixableReason, ReportChange, ReportDelivery, ReportEvent, ReportEventKind, ReportFinding,
    ReportReleaseBinding, ReportSplit, ReportState, StoredReportLifecycle,
    StoredReportReleaseBinding,
};
pub use crate::submission_gate::{
    ReleaseAccountStanding, ReleaseBlockReason, ReleaseContext, ReleaseScreenshotPolicy,
    ReleaseWorkingCopy, SubmissionGate,
};

pub use crate::report::{
    NewerObservationApproval, NewerObservationEvidence, StoredNewerObservationApproval,
};

pub use crate::observation_history::{ObservationHistoryAssessment, ObservationHistoryFinding};
