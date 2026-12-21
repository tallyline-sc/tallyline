// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A single reference check per open draft and reference revision.

use crate::api::model::{BackgroundEvent, View};
use crate::api::{Catalogue, ShellState};
use crate::attachment_controls;
use crate::catalogue::Message;
use crate::group_overview::{Coverage, Overview};
use crate::inspection_ticket::{InspectionSequence, InspectionTicket};
use crate::ocr_browser::{Inspection, Read};
use crate::ocr_fields::Target;
use egui::Ui;

#[path = "ocr_confirmation.rs"]
mod confirmation;
#[path = "ocr_sizes.rs"]
mod sizes;
#[path = "ocr_status.rs"]
mod status;
pub(crate) use confirmation::Approval;
pub(crate) use status::Selection;
use std::collections::BTreeMap;
use std::sync::Arc;
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_reporting::api::ManualReviewer;
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp};
use tallyline_workflows::api::model::{OcrDraft, ShopComparison};

#[derive(Clone)]
struct Context {
    policy: ManualReviewer,
    snapshot: Arc<ReferenceSnapshot>,
}

impl Context {
    fn matches(&self, other: &Self) -> bool {
        self.policy == other.policy && Arc::ptr_eq(&self.snapshot, &other.snapshot)
    }
}

/// Read-only comparison against one local catalogue revision.
pub struct OcrComparison {
    ticket: InspectionTicket,
    draft: Arc<OcrDraft>,
    context: Context,
}

/// The reference results for an immutable set of decisions.
#[derive(Debug)]
pub struct OcrResults {
    checked: Timestamp,
    values: BTreeMap<CommodityId, ShopComparison>,
}

impl OcrComparison {
    /// Identifies this attempt across catalogue and policy changes.
    #[must_use]
    pub const fn ticket(&self) -> InspectionTicket {
        self.ticket
    }

    /// Compares the saved values at worker execution time.
    #[must_use]
    pub fn assess(self, now: Timestamp) -> BackgroundEvent {
        let result = self
            .draft
            .comparisons(&self.context.policy, &self.context.snapshot, now);
        BackgroundEvent::OcrCompared {
            ticket: self.ticket,
            result: result.ok().map(|values| OcrResults {
                checked: now,
                values,
            }),
        }
    }
}

#[derive(Default)]
enum Check {
    #[default]
    Unavailable,
    Requested,
    Waiting(InspectionTicket),
    Ready(OcrResults, Coverage),
    Failed,
}

#[derive(Default)]
pub(crate) struct Review {
    context: Option<Context>,
    check: Check,
    overview: Overview,
    confirmation: confirmation::Confirmation,
    failed_approval: Option<Target>,
    status: status::Picker,
    observed_at: Option<Timestamp>,
}

impl Review {
    pub(crate) fn snapshot(&self) -> Option<&ReferenceSnapshot> {
        self.context
            .as_ref()
            .map(|context| context.snapshot.as_ref())
    }

    pub(crate) fn name(&self, id: CommodityId) -> Option<&str> {
        let name = self.snapshot()?.commodity(id)?.name().trim();
        (!name.is_empty()).then_some(name)
    }

    fn update(&mut self, context: Option<Context>, draft: &OcrDraft) {
        if let (Some(next), Some(old)) = (&context, &self.context)
            && old.matches(next)
        {
            return;
        }
        self.check = if context.is_some()
            && draft.choices.values().any(|row| {
                row.price.is_some()
                    || row.stock.is_some()
                    || row.sizes.is_some()
                    || row.status.is_some()
            }) {
            Check::Requested
        } else {
            Check::Unavailable
        };
        self.status.invalidate();
        self.context = context;
        self.confirmation.invalidate();
        self.overview = Overview::default();
    }

    fn take(
        &mut self,
        draft: &Arc<OcrDraft>,
        sequence: &mut InspectionSequence,
    ) -> Option<Box<OcrComparison>> {
        if !matches!(self.check, Check::Requested) {
            return None;
        }
        let context = self.context.as_ref()?;
        let Some(ticket) = sequence.next() else {
            self.check = Check::Failed;
            return None;
        };
        self.check = Check::Waiting(ticket);
        Some(Box::new(OcrComparison {
            ticket,
            draft: Arc::clone(draft),
            context: context.clone(),
        }))
    }

    pub(crate) fn receive(
        &mut self,
        ticket: InspectionTicket,
        result: Option<OcrResults>,
        order: &[CommodityId],
    ) {
        if matches!(self.check, Check::Waiting(expected) if expected == ticket) {
            self.check = match result {
                Some(checked) => {
                    let coverage = self.overview.index_saved(order, &checked.values);
                    Check::Ready(checked, coverage)
                }
                None => Check::Failed,
            };
        }
    }

    pub(crate) fn summary(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        order: &[CommodityId],
    ) -> Option<usize> {
        if let Some(target) = self.failed_approval {
            let text = target.approval_failure(catalogue);
            crate::diagnostics::status(ui, &text);
        }
        match &self.check {
            Check::Unavailable => {
                attachment_controls::status(ui, catalogue, Message::ReviewGroupUnavailable);
            }
            Check::Requested | Check::Waiting(_) => {
                attachment_controls::status(ui, catalogue, Message::ReviewUpdating);
            }
            Check::Failed => {
                attachment_controls::status(ui, catalogue, Message::ReviewGroupUnavailable);
                let key = Message::ReviewRetry;
                if attachment_controls::button(ui, catalogue, key, key, true).clicked() {
                    self.check = Check::Requested;
                    ui.ctx().request_repaint();
                }
            }
            Check::Ready(result, coverage) => {
                coverage.show(ui, catalogue);
                if coverage.compared > 0 || coverage.other_compared {
                    ui.label(catalogue.at_time(Message::HomeOcrCompared, result.checked));
                    return self.overview.saved(ui, catalogue, order);
                }
                attachment_controls::status(ui, catalogue, Message::ReviewGroupUnavailable);
            }
        }
        None
    }

    pub(crate) fn field(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        response: &egui::Response,
        target: Target,
        theme: tallyline_egui::Theme,
    ) -> Option<String> {
        let Check::Ready(result, _) = &self.check else {
            return None;
        };
        let row = result.values.get(&target.0)?;
        let Some(amount) = target.1.amount() else {
            let status = row.status()?;
            let source = crate::group_inputs::source(Some(row));
            crate::manual_review_details::status_comparison(ui, source, status, catalogue, theme);
            if self.overview.visit_status(response, target.0) {
                crate::control_focus::reveal(ui, response);
            }
            return Some(crate::manual_review_text::status_description(
                source, status, catalogue,
            ));
        };
        let jumped = self
            .overview
            .visit(response, crate::group_overview::Target(target.0, amount));
        let description =
            crate::group_inputs::show_comparison(ui, catalogue, response, amount, Some(row), theme);
        if jumped {
            crate::control_focus::reveal(ui, response);
        }
        description
    }
}

impl ShellState {
    pub(crate) fn shop_reviewer(&self) -> Option<ManualReviewer> {
        (self.channel_mapping_loaded() && !self.busy()).then(|| {
            ManualReviewer::new(
                self.game_witness().settings.environment_mapping.clone(),
                self.settings().stock_settings(),
                None,
            )
        })
    }

    pub(crate) fn sync_ocr_comparison(&mut self) {
        let Inspection::Open(draft, ..) = &self.ocr.inspection else {
            return;
        };
        let context = self.shop_reviewer().and_then(|policy| {
            let snapshot = self.channel_snapshot(draft.key.environment())?;
            if draft.reference_environment() != Some(snapshot.environment()) {
                return None;
            }
            Some(Context {
                policy,
                snapshot: Arc::clone(snapshot),
            })
        });
        let observed_at = self.references().observed_at();
        if let Inspection::Open(draft, rows, ..) = &mut self.ocr.inspection {
            rows.review.observed_at = observed_at;
            rows.review.update(context, draft);
        }
    }

    /// Takes the current draft comparison once, without requesting an image or a refresh.
    pub fn take_ocr_comparison(&mut self) -> Option<Box<OcrComparison>> {
        if self.view() != View::Home {
            return None;
        }
        self.sync_ocr_comparison();
        let Inspection::Open(draft, rows, _, preview) = &mut self.ocr.inspection else {
            return None;
        };
        if self.ocr.active.is_some() || matches!(preview, crate::ocr_panels::Preview::Queued(..)) {
            return None;
        }
        let request = rows.review.take(draft, &mut self.ocr.sequence)?;
        self.ocr.active = Some(Read::Comparison(request.ticket()));
        Some(request)
    }
}
