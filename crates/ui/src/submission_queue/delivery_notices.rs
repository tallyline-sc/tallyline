// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unresolved delivery changes announced after the initial queue snapshot.

use crate::api::Catalogue;
use crate::catalogue::Message;
use egui::accesskit::Live;
use egui::{Ui, UiBuilder};
use std::collections::BTreeMap;
use tallyline_submission::api::model::{
    JobId, JobPhase, SubmissionCorrection, SubmissionJob, SubmissionResult,
};

pub(super) fn uncertain_delivery(job: &SubmissionJob) -> bool {
    job.phase() == JobPhase::OutcomeUnknown
        && job.unknown_decision().is_none()
        && job.verified_row_receipts().count() < job.request().rows().len()
}

#[derive(Default)]
pub(crate) struct DeliveryNotices(BTreeMap<JobId, DeliveryNotice>);

impl DeliveryNotices {
    pub(super) fn observe(&mut self, previous: Option<JobPhase>, job: &SubmissionJob) {
        let Some(notice) = DeliveryNotice::for_job(job) else {
            self.0.remove(&job.id());
            return;
        };
        if previous != Some(job.phase()) {
            self.0.insert(job.id(), notice);
        }
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, catalogue: &Catalogue) {
        self.0.retain(|&job, notice| {
            let id = ui.make_persistent_id(("delivery-notice", job.0));
            !ui.scope_builder(UiBuilder::new().scope_id(id), |ui| {
                notice.dismissed(ui, catalogue, job)
            })
            .inner
        });
    }
}

#[derive(Clone, Copy)]
enum DeliveryNotice {
    Unknown,
    Rejected(SubmissionCorrection),
}

impl DeliveryNotice {
    fn for_job(job: &SubmissionJob) -> Option<Self> {
        if uncertain_delivery(job) {
            return Some(Self::Unknown);
        }
        let SubmissionResult::Rejected(refusal) = job.result()?.final_result() else {
            return None;
        };
        if job.phase() != JobPhase::Rejected {
            return None;
        }
        let correction = refusal.correction();
        if correction == SubmissionCorrection::ReviewClient && !job.can_duplicate_rejected() {
            return None;
        }
        Some(Self::Rejected(correction))
    }

    fn dismissed(self, ui: &mut Ui, catalogue: &Catalogue, job: JobId) -> bool {
        let message = match self {
            Self::Unknown => Message::QueueUnknownNotice,
            Self::Rejected(SubmissionCorrection::ReviewClient) => {
                Message::QueueRejectedReviewNotice
            }
            Self::Rejected(SubmissionCorrection::NewCapture) => Message::QueueRejectedCaptureNotice,
        };
        let label = ui.label(catalogue.queue_job(message, job));
        ui.ctx()
            .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
        if matches!(self, Self::Unknown) {
            return false;
        }
        let dismiss = catalogue.queue_job(Message::QueueDismissRejection, job);
        let button = ui.button(tallyline_egui::button_text(dismiss));
        crate::control_focus::retain_labelled(ui, &button, &label);
        button.clicked()
    }
}
