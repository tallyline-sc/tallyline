// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Correlates explicit comparisons with the open revision and selected partner.

use crate::api::ShellState;
use crate::api::model::View;
use crate::inspection_ticket::InspectionTicket;
use crate::ocr_browser::{Inspection, OcrBrowser, Read, Rows};
use crate::ocr_combine::{Combine, Phase};
use crate::ocr_navigation::Cursor;
use std::sync::Arc;
use tallyline_reporting::api::model::ReportId;
use tallyline_workflows::api::model::{
    OcrDraft, OcrDraftError, OcrMergePlan, OcrMergePreview, OcrPageOrder,
};

/// A confirmed set of field decisions for the serial image worker.
pub struct OcrCombineRequest {
    /// Correlation with this save attempt.
    pub ticket: InspectionTicket,
    /// Two revisions and the selected report per differing field.
    pub plan: Arc<OcrMergePlan>,
}

/// An explicit request to compare two saved drafts in one local read.
pub struct OcrMergeRequest {
    /// Correlation with the open selection.
    pub ticket: InspectionTicket,
    /// Expected revision and displayed choices.
    pub shown: Arc<OcrDraft>,
    /// Second local draft to load.
    pub other: ReportId,
}

/// An explicit request to measure saved shop scrollbars.
pub struct OcrOrderRequest {
    /// Correlation with the displayed pair.
    pub ticket: InspectionTicket,
    /// Expected report identities and revisions.
    pub pair: Arc<OcrMergePreview>,
}

pub(crate) enum Order {
    Idle,
    Queued,
    Waiting(InspectionTicket),
    Ready(OcrPageOrder, Cursor),
    Failed,
}

#[derive(Default)]
pub(crate) struct Merge {
    pub(crate) candidate: Cursor,
    pub(crate) state: Comparison,
}

#[derive(Default)]
pub(crate) enum Comparison {
    #[default]
    Idle,
    Queued(ReportId),
    Waiting(InspectionTicket, ReportId),
    Ready(Combine, Cursor, Order),
    Ineligible,
    Failed(OcrDraftError),
}

impl ShellState {
    /// Takes a joint scrollbar request without implicitly opening any saved page.
    pub fn take_ocr_order(&mut self) -> Option<OcrOrderRequest> {
        if self.view() != View::Home || self.ocr.active.is_some() {
            return None;
        }
        let Inspection::Open(_, rows, ..) = &mut self.ocr.inspection else {
            return None;
        };
        let Comparison::Ready(pair, _, order) = &mut rows.merge.as_mut()?.state else {
            return None;
        };
        if !matches!(order, Order::Queued) {
            return None;
        }
        let Some(ticket) = self.ocr.sequence.next() else {
            *order = Order::Failed;
            return None;
        };
        self.ocr.active = Some(Read::Order(ticket));
        *order = Order::Waiting(ticket);
        Some(OcrOrderRequest {
            ticket,
            pair: pair.plan.shared_pair(),
        })
    }

    /// Takes an explicit comparison once, serialised with other inspection reads.
    pub fn take_ocr_merge(&mut self) -> Option<Box<OcrMergeRequest>> {
        if self.view() != View::Home || self.ocr.active.is_some() {
            return None;
        }
        let Inspection::Open(draft, rows, ..) = &mut self.ocr.inspection else {
            return None;
        };
        let merge = rows.merge.as_mut()?;
        let Comparison::Queued(other) = merge.state else {
            return None;
        };
        let Some(ticket) = self.ocr.sequence.next() else {
            merge.state = Comparison::Failed(OcrDraftError::Unavailable);
            return None;
        };
        self.ocr.active = Some(Read::Merge(ticket));
        merge.state = Comparison::Waiting(ticket, other);
        Some(Box::new(OcrMergeRequest {
            ticket,
            shown: Arc::clone(draft),
            other,
        }))
    }
}

impl OcrBrowser {
    pub(crate) fn ordered(
        &mut self,
        ticket: InspectionTicket,
        result: Result<OcrPageOrder, OcrDraftError>,
    ) {
        let Some((rows, _)) = self.complete(Read::Order(ticket)) else {
            return;
        };
        let Some(merge) = &mut rows.merge else {
            return;
        };
        let Comparison::Ready(_, _, order) = &mut merge.state else {
            return;
        };
        if !matches!(order, Order::Waiting(expected) if *expected == ticket) {
            return;
        }
        match result {
            Ok(pages) => *order = Order::Ready(pages, Cursor::default()),
            Err(
                error
                @ (OcrDraftError::Conflict | OcrDraftError::Grouping | OcrDraftError::Invalid),
            ) => merge.state = Comparison::Failed(error),
            Err(OcrDraftError::Evidence(_) | OcrDraftError::Unavailable) => *order = Order::Failed,
        }
    }

    pub(crate) fn compared_drafts(
        &mut self,
        ticket: InspectionTicket,
        result: Result<OcrMergePreview, OcrDraftError>,
    ) {
        if self.complete(Read::Merge(ticket)).is_none() {
            return;
        }
        let Inspection::Open(draft, rows, ..) = &mut self.inspection else {
            return;
        };
        let Some(merge) = &mut rows.merge else {
            return;
        };
        let Comparison::Waiting(expected, other) = merge.state else {
            return;
        };
        if expected == ticket {
            merge.state = match result {
                Ok(pair) if pair.matches(draft, other) => {
                    Comparison::Ready(Combine::new(pair), Cursor::default(), Order::Idle)
                }
                Ok(_) => Comparison::Failed(OcrDraftError::Conflict),
                Err(error) => Comparison::Failed(error),
            };
        }
    }
}

impl Rows {
    pub(crate) fn combining(&self) -> bool {
        self.merge.as_ref().is_some_and(|merge| {
            matches!(&merge.state, Comparison::Ready(combine, ..) if matches!(combine.phase, Phase::Queued | Phase::Waiting))
        })
    }
}

impl ShellState {
    /// Takes one explicitly confirmed merge after all preceding image work.
    pub fn take_ocr_combine(&mut self) -> Option<OcrCombineRequest> {
        if self.view() != View::Home || self.ocr.active.is_some() {
            return None;
        }
        let Inspection::Open(_, rows, ..) = &mut self.ocr.inspection else {
            return None;
        };
        let Comparison::Ready(combine, ..) = &mut rows.merge.as_mut()?.state else {
            return None;
        };
        if !matches!(combine.phase, Phase::Queued) {
            return None;
        }
        let Some(ticket) = self.ocr.sequence.next() else {
            combine.phase = Phase::Failed;
            return None;
        };
        self.ocr.active = Some(Read::Combine(ticket));
        combine.phase = Phase::Waiting;
        Some(OcrCombineRequest {
            ticket,
            plan: Arc::clone(&combine.plan),
        })
    }
}

impl OcrBrowser {
    pub(crate) fn combined(&mut self, ticket: InspectionTicket, result: Result<(), OcrDraftError>) {
        let Some((rows, _)) = self.complete(Read::Combine(ticket)) else {
            return;
        };
        let Some(merge) = &mut rows.merge else { return };
        let Comparison::Ready(combine, ..) = &mut merge.state else {
            return;
        };
        if !matches!(combine.phase, Phase::Waiting) {
            return;
        }
        match result {
            Ok(()) => {
                let pair = combine.plan.pair();
                let (current, other) = (pair.current(), pair.other());
                self.inspection = Inspection::Closed;
                if let Some(Ok(list)) = &mut self.list {
                    list.retain(|&id| id != other);
                }
                self.created(current);
                self.combined_notice = Some(current);
            }
            Err(OcrDraftError::Evidence(_) | OcrDraftError::Unavailable) => {
                combine.phase = Phase::Failed
            }
            Err(OcrDraftError::Invalid) => merge.state = Comparison::Ineligible,
            Err(error) => merge.state = Comparison::Failed(error),
        }
    }
}
