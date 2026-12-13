// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Domain-derived explicit receipt-resolution intent without rendering or I/O.

use tallyline_shared_kernel::api::model::RowId;
use tallyline_submission::api::model::{ReceiptDecision, SubmissionJob};
/// An explicit user action without permission to replay the original POST.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolutionQueueAction {
    /// Records a statement independently of positive remote proof.
    Decide(ReceiptDecision),
    /// Records an explicit statement for one unresolved partial row.
    DecideRow {
        /// The exact immutable local row.
        row: RowId,
        /// The user's statement without a remote identity.
        decision: ReceiptDecision,
    },
    /// Reads bounded positive remote evidence for the original attempt.
    CheckReceipt,
    /// Creates a separate unreviewed Draft from eligible immutable submission history.
    DuplicateAsDraft,
    /// Copies the exact selected rows of a resolved partial submission in source order.
    DuplicateSelected(Vec<RowId>),
}
impl ResolutionQueueAction {
    pub(crate) fn requires_source(&self) -> bool {
        matches!(self, Self::DuplicateAsDraft | Self::DuplicateSelected(_))
    }

    pub(crate) fn eligible(&self, job: &SubmissionJob, copy_available: bool) -> bool {
        match self {
            Self::Decide(_) => job.can_decide_unknown(),
            Self::DecideRow { row, .. } => job.can_decide_row(*row),
            Self::CheckReceipt => job.can_check_receipts(),
            Self::DuplicateAsDraft => {
                copy_available && (job.can_duplicate_unknown() || job.can_duplicate_rejected())
            }
            Self::DuplicateSelected(rows) => copy_available && job.can_copy_selection(rows),
        }
    }
}
