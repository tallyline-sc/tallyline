// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atomic admission of a checked worksheet and all of its redacted evidence.

use crate::api::{SqliteReferenceCache, StorageError};
use crate::ocr_read;
use rusqlite::{Connection, TransactionBehavior};
use std::collections::BTreeMap;
use tallyline_reporting::api::ReportGrouper;
use tallyline_reporting::api::model::{GroupDestination, ReportMembership, ReportState};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{EventId, EventSource, ReportId, Timestamp};
use tallyline_workflows::api::model::{
    DraftEvidence, IncomingPages, OcrDecision, OcrDraft, OcrDraftError, OcrMergePlan,
    OcrMergePreview, OcrPage, PanelCopyFailure, PanelView, StagedEvidence,
};
use tallyline_workflows::api::{OcrDraftStore, PanelCopyStore};

#[path = "ocr_join.rs"]
mod join;
#[path = "ocr_merge.rs"]
mod merge;
#[path = "ocr_prepare.rs"]
mod preparation;
#[path = "ocr_split.rs"]
mod split;
#[path = "ocr_update.rs"]
mod update;

/// A single decision about the displayed worksheet and all nearby open reports.
pub struct OcrGrouping {
    reports: BTreeMap<ReportId, [u8; 32]>,
    incoming: [u8; 32],
}

impl OcrGrouping {
    /// Returns every matching report in ascending identity order.
    pub fn reports(&self) -> impl ExactSizeIterator<Item = ReportId> + '_ {
        self.reports.keys().copied()
    }
}

fn unavailable(_: rusqlite::Error) -> OcrDraftError {
    OcrDraftError::Unavailable
}

fn failure(error: StorageError) -> OcrDraftError {
    match error {
        StorageError::InvalidCache => OcrDraftError::Invalid,
        StorageError::Database(_)
        | StorageError::InvalidBackup
        | StorageError::RestoreRequired(_)
        | StorageError::Filesystem(_)
        | StorageError::RollbackFailed(_)
        | StorageError::MigrationBackupRequired
        | StorageError::UnsupportedSchema { .. } => OcrDraftError::Unavailable,
    }
}

impl OcrDraftStore for SqliteReferenceCache {
    type Grouping = OcrGrouping;

    fn ocr_grouping(
        &mut self,
        staged: &StagedEvidence<'_>,
    ) -> Result<Option<OcrGrouping>, OcrDraftError> {
        let tx = self.connection.transaction().map_err(unavailable)?;
        let reports = candidates(&tx, staged.draft())?;
        let grouping = if reports.is_empty() {
            None
        } else {
            let incoming = preparation::prepare(&tx, staged)?.fingerprint()?;
            Some(OcrGrouping { reports, incoming })
        };
        tx.commit().map_err(unavailable)?;
        Ok(grouping)
    }

    fn preview_ocr_join(
        &mut self,
        staged: &StagedEvidence<'_>,
        grouping: &OcrGrouping,
        target: ReportId,
    ) -> Result<OcrMergePlan<IncomingPages>, OcrDraftError> {
        let tx = self.connection.transaction().map_err(unavailable)?;
        let (current, incoming) = join::sources(&tx, staged, grouping, target)?;
        tx.commit().map_err(unavailable)?;
        OcrMergePlan::incoming(&current, &incoming)
    }

    fn join_ocr(
        &mut self,
        staged: &StagedEvidence<'_>,
        grouping: &OcrGrouping,
        plan: &OcrMergePlan<IncomingPages>,
        read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
        clock: &impl Clock,
    ) -> Result<(), OcrDraftError> {
        let target = plan.pair().current();
        let snapshot = self.connection.transaction().map_err(unavailable)?;
        let (current, incoming) = join::sources(&snapshot, staged, grouping, target)?;
        snapshot.commit().map_err(unavailable)?;
        let part = plan.assemble(&current, &incoming, clock.now(), read)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let (checked, prepared) = join::checked(&tx, staged, grouping, target)?;
        plan.check(&checked, &incoming, clock.now())?;
        join::apply(&tx, &checked, prepared, part)?;
        tx.commit().map_err(unavailable)
    }

    fn create_separate_ocr(
        &mut self,
        staged: &StagedEvidence<'_>,
        copies: &impl PanelCopyStore,
        now: Timestamp,
        confirmed: &OcrGrouping,
    ) -> Result<ReportId, OcrDraftError> {
        self.commit_ocr(staged, copies, now, Some(confirmed))
    }

    fn create_ocr(
        &mut self,
        staged: &StagedEvidence<'_>,
        copies: &impl PanelCopyStore,
        now: Timestamp,
    ) -> Result<ReportId, OcrDraftError> {
        self.commit_ocr(staged, copies, now, None)
    }

    fn preview_ocr_merge(
        &mut self,
        shown: &OcrDraft,
        other: ReportId,
    ) -> Result<OcrMergePreview, OcrDraftError> {
        let [current, candidate] = self.open_ocr_pair(shown.id, other)?;
        OcrMergePreview::compare(shown, &current, &candidate)
    }

    fn merge_ocr(
        &mut self,
        plan: &OcrMergePlan,
        read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
        clock: &impl Clock,
    ) -> Result<(), OcrDraftError> {
        let pair = plan.pair();
        let [current, other] = self.open_ocr_pair(pair.current(), pair.other())?;
        let merged = plan.assemble(&current, &other, clock.now(), read)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        merge::apply(&tx, plan, merged, clock)?;
        tx.commit().map_err(unavailable)
    }

    fn split_ocr(
        &mut self,
        shown: &OcrDraft,
        keep: usize,
        read: impl FnMut(&OcrPage) -> Result<PanelView, PanelCopyFailure>,
        clock: &impl Clock,
    ) -> Result<ReportId, OcrDraftError> {
        let current = self.open_ocr(shown.id)?.ok_or(OcrDraftError::Conflict)?;
        current.check_split(shown, clock.now())?;
        let parts = current.split_at_capture(keep, read)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let id = split::apply(&tx, shown, parts, clock)?;
        tx.commit().map_err(unavailable)?;
        Ok(id)
    }

    fn open_ocr_pair(
        &mut self,
        current: ReportId,
        other: ReportId,
    ) -> Result<[OcrDraft; 2], OcrDraftError> {
        if current == other {
            return Err(OcrDraftError::Grouping);
        }
        let tx = self.connection.transaction().map_err(unavailable)?;
        let load = |id| {
            ocr_read::read(&tx, id)
                .map_err(failure)?
                .ok_or(OcrDraftError::Conflict)
        };
        let current = load(current)?;
        let candidate = load(other)?;
        if current.pages.len() + candidate.pages.len() > ocr_read::MAX_PAGES {
            return Err(OcrDraftError::Invalid);
        }
        tx.commit().map_err(unavailable)?;
        Ok([current, candidate])
    }

    fn open_ocr(&mut self, id: ReportId) -> Result<Option<OcrDraft>, OcrDraftError> {
        let tx = self.connection.transaction().map_err(unavailable)?;
        let record = ocr_read::read(&tx, id).map_err(failure)?;
        tx.commit().map_err(unavailable)?;
        Ok(record)
    }

    fn apply_ocr_decision(
        &mut self,
        shown: &OcrDraft,
        decision: OcrDecision<'_>,
        clock: &impl Clock,
    ) -> Result<OcrDraft, OcrDraftError> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let saved = update::apply(&tx, shown, decision, clock)?;
        tx.commit().map_err(unavailable)?;
        Ok(saved)
    }

    fn ocr_drafts(&mut self) -> Result<Vec<ReportId>, OcrDraftError> {
        let tx = self.connection.transaction().map_err(unavailable)?;
        let ids = ocr_read::ids(&tx).map_err(failure)?;
        tx.commit().map_err(unavailable)?;
        Ok(ids)
    }
}

impl SqliteReferenceCache {
    fn commit_ocr(
        &mut self,
        staged: &StagedEvidence<'_>,
        copies: &impl PanelCopyStore,
        now: Timestamp,
        confirmed: Option<&OcrGrouping>,
    ) -> Result<ReportId, OcrDraftError> {
        staged.verify(copies).map_err(OcrDraftError::Evidence)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let prepared = checked_preparation(&tx, staged, confirmed)?;
        let row = prepared.insert(&tx, now)?;
        let id = publish(&tx, row)?;
        tx.commit().map_err(unavailable)?;
        Ok(id)
    }
}

fn publish(tx: &rusqlite::Transaction<'_>, row: i64) -> Result<ReportId, OcrDraftError> {
    let id = ReportId(row.try_into().map_err(|_| OcrDraftError::Invalid)?);
    ocr_read::read(tx, id)
        .map_err(failure)?
        .ok_or(OcrDraftError::Invalid)?;
    let event = EventId::new(EventSource::Reporting, id.0, 0).ok_or(OcrDraftError::Invalid)?;
    crate::queue::outbox(tx, "reporting", event, "draft_created")
        .map_err(|_| OcrDraftError::Unavailable)?;
    Ok(id)
}

fn candidates(
    db: &Connection,
    draft: &DraftEvidence,
) -> Result<BTreeMap<ReportId, [u8; 32]>, OcrDraftError> {
    let mut reports = BTreeMap::new();
    let source = draft
        .pages()
        .first()
        .ok_or(OcrDraftError::Invalid)?
        .source();
    for page in draft.pages() {
        if ocr_read::claimed(db, page.source().capture()).map_err(unavailable)? {
            return Err(OcrDraftError::Conflict);
        }
    }
    let grouper = ReportGrouper::new(draft.window());
    for id in ocr_read::ordered_ids(db).map_err(failure)? {
        let header = ocr_read::checked_header(db, id).map_err(failure)?;
        let other = header.value.membership().map_err(failure)?;
        if other.environment != source.environment() {
            continue;
        }
        let membership = ReportMembership::new(id, ReportState::Draft, &other.group)
            .map_err(|_| OcrDraftError::Invalid)?;
        let destination = grouper
            .destination(draft.group(), &[membership])
            .map_err(|_| OcrDraftError::Invalid)?;
        if destination != GroupDestination::New {
            reports.insert(id, header.binding);
        }
    }
    Ok(reports)
}

fn checked_preparation(
    tx: &Connection,
    staged: &StagedEvidence<'_>,
    confirmed: Option<&OcrGrouping>,
) -> Result<preparation::Prepared, OcrDraftError> {
    let reports = candidates(tx, staged.draft())?;
    if !confirmed.map_or_else(|| reports.is_empty(), |choice| choice.reports == reports) {
        return Err(OcrDraftError::Grouping);
    }
    let prepared = preparation::prepare(tx, staged)?;
    if let Some(choice) = confirmed
        && choice.incoming != prepared.fingerprint()?
    {
        return Err(OcrDraftError::Grouping);
    }
    Ok(prepared)
}
