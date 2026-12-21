// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One local OCR inspection at a time, independent of manual submission.

use crate::api::ShellState;
use crate::catalogue::Message;
use crate::inspection_ticket::{InspectionSequence, InspectionTicket};
use crate::ocr_navigation::Cursor;
use crate::ocr_panels::{OcrPanelRequest, Preview};
use std::collections::BTreeMap;
use std::sync::Arc;
use tallyline_reporting::api::model::ReportId;
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp};

#[path = "ocr_corrections.rs"]
mod corrections;
pub(crate) use corrections::Correction;
#[path = "ocr_edit.rs"]
mod edit;
pub(crate) use edit::AgeEditor;
pub use edit::OcrDecisionRequest;
use tallyline_workflows::api::model::{OcrDraft, OcrDraftError};

#[derive(Default)]
pub(crate) struct OcrBrowser {
    pub(crate) list: Option<Result<Vec<ReportId>, OcrDraftError>>,
    pub(crate) page: Cursor,
    pub(crate) inspection: Inspection,
    pub(crate) sequence: InspectionSequence,
    pub(crate) active: Option<Read>,
    pub(crate) split_notice: Option<ReportId>,
    pub(crate) combined_notice: Option<ReportId>,
}

#[derive(PartialEq, Eq)]
pub(crate) enum Read {
    Comparison(InspectionTicket),
    Merge(InspectionTicket),
    Order(InspectionTicket),
    Split(InspectionTicket),
    Combine(InspectionTicket),
    Panels(OcrPanelRequest),
}

#[derive(Default)]
pub(crate) enum Inspection {
    #[default]
    Closed,
    Queued(ReportId, InspectionTicket),
    Waiting(ReportId, InspectionTicket),
    Failed(ReportId),
    Open(Arc<OcrDraft>, Box<Rows>, Cursor, Preview),
}

pub(crate) struct Rows {
    pub(crate) age: AgeEditor,
    pub(crate) split: crate::ocr_split::Split,
    pub(crate) correction: Correction,
    pub(crate) order: Vec<CommodityId>,
    pub(crate) hints: Vec<crate::group_hints::Hint<CommodityId>>,
    pub(crate) original_focus: Option<egui::Id>,
    pub(crate) originals: Option<Cursor>,
    pub(crate) findings_page: Option<Cursor>,
    pub(crate) review: crate::ocr_comparison::Review,
    pub(crate) merge: Option<crate::ocr_merge::Merge>,
    pub(crate) cursor: Cursor,
}

impl Rows {
    fn new(draft: &OcrDraft, ticket: InspectionTicket, checked: Timestamp) -> Self {
        let pages: BTreeMap<_, _> = draft
            .pages
            .iter()
            .enumerate()
            .map(|(index, page)| (page.image.origin().id, index))
            .collect();
        let mut order: Vec<_> = draft.choices.keys().copied().collect();
        order.sort_by_cached_key(|id| {
            draft
                .choices
                .get(id)
                .into_iter()
                .flat_map(|choices| &choices.sources)
                .filter_map(|source| Some((*pages.get(&source.capture)?, source.card)))
                .min()
                .unwrap_or((usize::MAX, usize::MAX))
        });
        let findings = &draft.findings;
        let sources = draft.pages.iter().map(|page| page.image.origin().id);
        let mut hints = crate::group_hints::coverage(findings, sources)
            .unwrap_or_else(|| vec![crate::group_hints::Hint::Status(Message::HomeOcrError)]);
        crate::group_hints::add(
            &mut hints,
            findings,
            &std::collections::HashSet::new(),
            std::convert::identity,
            None,
        );
        Self {
            age: AgeEditor::new(ticket, checked),
            split: Default::default(),
            correction: Default::default(),
            order,
            hints,
            original_focus: None,
            originals: None,
            findings_page: None,
            review: Default::default(),
            merge: None,
            cursor: Cursor::default(),
        }
    }
}

impl Inspection {
    pub(crate) fn selected(&self) -> Option<ReportId> {
        match self {
            Self::Closed => None,
            Self::Queued(id, _) | Self::Waiting(id, _) | Self::Failed(id) => Some(*id),
            Self::Open(draft, ..) => Some(draft.id),
        }
    }
}

impl OcrBrowser {
    pub(crate) fn complete(&mut self, read: Read) -> Option<(&mut Rows, &mut Preview)> {
        if self.active.as_ref() != Some(&read) {
            return None;
        }
        self.active = None;
        match &mut self.inspection {
            Inspection::Open(_, rows, _, preview) => Some((rows, preview)),
            Inspection::Closed
            | Inspection::Queued(..)
            | Inspection::Waiting(..)
            | Inspection::Failed(_) => None,
        }
    }

    pub(crate) fn load(&mut self, list: Result<Vec<ReportId>, OcrDraftError>) {
        self.split_notice = None;
        self.combined_notice = None;
        self.list = Some(list);
        self.page = Cursor::default();
        self.inspection = Inspection::Closed;
    }

    pub(crate) fn joined(&mut self, id: ReportId) {
        if self.inspection.selected() == Some(id) {
            self.inspection = Inspection::Closed;
        }
        self.created(id);
    }

    pub(crate) fn created(&mut self, id: ReportId) {
        if let Inspection::Open(_, rows, ..) = &mut self.inspection
            && !rows.combining()
        {
            rows.merge = None;
        }
        let Some(Ok(list)) = &mut self.list else {
            return;
        };
        list.retain(|&other| other != id);
        list.insert(0, id);
        self.page.index = self
            .inspection
            .selected()
            .and_then(|selected| list.iter().position(|&item| item == selected))
            .unwrap_or_default()
            / crate::shell_metrics::DRAFTS_PER_PAGE;
    }

    pub(crate) fn hide_panels(&mut self) {
        if let Inspection::Open(_, _, _, preview) = &mut self.inspection {
            *preview = Preview::Closed;
        }
    }

    pub(crate) fn toggle(&mut self, id: ReportId) {
        self.split_notice = None;
        self.combined_notice = None;
        self.inspection = if self.inspection.selected() == Some(id) {
            Inspection::Closed
        } else if let Some(ticket) = self.sequence.next() {
            Inspection::Queued(id, ticket)
        } else {
            Inspection::Failed(id)
        };
    }

    pub(crate) fn unavailable(&mut self, ticket: InspectionTicket) {
        if let Inspection::Waiting(id, expected) = self.inspection
            && ticket == expected
        {
            self.inspection = Inspection::Failed(id);
        }
    }

    pub(crate) fn receive(
        &mut self,
        ticket: InspectionTicket,
        checked: Timestamp,
        result: Result<Box<OcrDraft>, OcrDraftError>,
    ) {
        let Inspection::Waiting(id, expected) = self.inspection else {
            return;
        };
        if ticket == expected {
            self.inspection = match result {
                Ok(draft) if draft.id == id => {
                    let rows = Rows::new(&draft, ticket, checked);
                    Inspection::Open(
                        Arc::from(draft),
                        Box::new(rows),
                        Cursor::default(),
                        Preview::Closed,
                    )
                }
                Ok(_) | Err(_) => Inspection::Failed(id),
            };
        }
    }
}

impl ShellState {
    /// Takes the selected local read once, keeping the ticket until the response arrives.
    pub fn take_ocr_request(&mut self) -> Option<(InspectionTicket, ReportId)> {
        let Inspection::Queued(id, ticket) = self.ocr.inspection else {
            return None;
        };
        self.ocr.inspection = Inspection::Waiting(id, ticket);
        Some((ticket, id))
    }

    /// Takes a single masked source request after an explicit selection.
    pub fn take_ocr_panel_request(&mut self) -> Option<OcrPanelRequest> {
        let Inspection::Open(_, _, _, preview) = &mut self.ocr.inspection else {
            return None;
        };
        if self.ocr.active.is_some() {
            return None;
        }
        let request = preview.take_request()?;
        self.ocr.active = Some(Read::Panels(request));
        Some(request)
    }
}
