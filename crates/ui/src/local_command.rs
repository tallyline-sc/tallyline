// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded desktop commands for the settings worker.

use crate::api::model::{FolderCheck, FolderRequest, FolderTicket, SettingsCommand};
use tallyline_capture::api::model::ImportedCapture;
use tallyline_workflows::api::ConfirmedDiagnosticExport;

/// One requested operation on the local worker, with no automatic retries.
pub enum LocalCommand {
    /// Read one unclaimed file refusal without opening its original path.
    ReviewRefusal(crate::api::model::RetryLookup),
    /// Persist the exact worksheet selected in the local preview.
    SaveOcr(Box<crate::ocr_save::OcrSaveRequest>),
    /// Compare saved amounts with local reference data.
    CheckOcr(Box<crate::ocr_comparison::OcrComparison>),
    /// Measure the joint order of two explicitly selected drafts.
    OrderOcrPages(crate::ocr_merge::OcrOrderRequest),
    /// Split the displayed revision at a confirmed chronological boundary.
    SplitOcr(crate::ocr_split::OcrSplitRequest),
    /// Apply explicit decisions to both checked OCR drafts.
    CombineOcr(crate::ocr_merge::OcrCombineRequest),
    /// Compare saved working values across two local drafts.
    PreviewOcrMerge(Box<crate::ocr_merge::OcrMergeRequest>),
    /// Persist one user decision on the displayed revision.
    DecideOcr(Box<crate::ocr_browser::OcrDecisionRequest>),
    /// Read one OCR Draft without accessing the original screenshot.
    OpenOcr {
        /// Identifies the current local inspection.
        ticket: crate::inspection_ticket::InspectionTicket,
        /// Saved report selected in the workspace.
        id: tallyline_reporting::api::model::ReportId,
    },
    /// Open one masked source after rechecking its membership in the saved report.
    OpenOcrPanels(crate::ocr_panels::OcrPanelRequest),
    /// Inspect one registered image without changing its channel or creating a Report.
    InspectCapture(crate::capture_inspection::CaptureRequest),
    /// Compare a prepared local selector with the displayed cached terminals.
    CheckLocation(crate::location_check::LocationCheck),
    /// Read unconfirmed rows from the corrected shop and its cached vocabulary.
    CheckShop(crate::shop_check::ShopCheck),
    /// Compare the two local readings against cached assortments.
    CheckShopTerminals(crate::shop_terminal::ShopTerminalCheck),
    /// Combine the selected local readings for inspection without confirming any values.
    CheckShopGroup(Box<crate::shop_comparison::ShopGroupCheck>),
    /// Persist the displayed image's explicit channel choice once.
    AssignCapture {
        /// Session-local acknowledgement identity.
        ticket: u64,
        /// Pending image as shown before the choice.
        expected: ImportedCapture,
        /// Image with the chosen channel and its displayed UEX target.
        chosen: ImportedCapture,
    },
    /// Persist the confirmed or earlier timestamp of one queued file.
    ConfirmCaptureTime {
        /// Session-local acknowledgement identity.
        ticket: u64,
        /// Image with the uncertain time shown before the decision.
        expected: ImportedCapture,
        /// Explicitly selected observation instant.
        at: tallyline_shared_kernel::api::model::Timestamp,
        /// The release window or the exact expired time the user chose to keep.
        check: tallyline_workflows::api::model::CaptureTimeCheck,
    },
    /// Import once from the selected, confirmed session folders.
    ImportFolders(Box<crate::api::model::ImportRequest>),
    /// An explicitly requested directory metadata estimate.
    PreviewFolder(FolderRequest),
    /// Recheck a completed folder preview before adding it to this session.
    ConfirmFolder(FolderTicket),
    /// Check only the directory of a confirmed session entry.
    CheckFolder(FolderCheck),
    /// Recheck the local OCR reserve without inspecting file contents.
    CheckPanelSpace {
        /// Size of the last blocked pair, or zero for a reserve-only check.
        write_bytes: u64,
    },
    /// Inspect local masked OCR file sizes without creating a support export.
    CheckPanelUsage,
    /// One anonymous GET to check the active UEX connection.
    TestConnection,
    /// A settings change or refresh.
    Settings(SettingsCommand),
    /// A frozen diagnostic preview acknowledged for one local write.
    SaveDiagnostics {
        /// The user's transient selection of an existing private directory.
        directory: String,
        /// Masked sections as displayed to the user.
        export: ConfirmedDiagnosticExport,
    },
}
