// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit queue destination and working field choices.

use super::{OcrSaveAction, SaveAction, SaveState};
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::inspection_ticket::InspectionTicket;
use crate::{attachment_controls, control_focus, ocr_difference, pending_action};
use egui::Ui;
use std::sync::Arc;
use tallyline_egui::TypeStyle;
use tallyline_shared_kernel::api::model::ReportId;

impl SaveState {
    pub(crate) fn clicked(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        current: InspectionTicket,
        enabled: bool,
    ) -> Option<SaveAction> {
        let pending = self.pending();
        let active = match self {
            Self::Waiting { action, .. } => Some(&*action),
            Self::Queued { request, .. } => Some(request.action()),
            Self::Idle
            | Self::Choice { .. }
            | Self::Review { .. }
            | Self::Joined(_)
            | Self::Notice(_) => None,
        };
        match active {
            Some(OcrSaveAction::Join { plan, .. }) => {
                let label = catalogue.report_number(Message::QueueJoinSave, plan.pair().current());
                crate::ocr_combine::commit_button(ui, &label, false, true);
                return None;
            }
            Some(OcrSaveAction::Compare { target, .. }) => {
                ask(ui, catalogue, *target, false, true);
                return None;
            }
            _ => {}
        }
        let other = match self {
            Self::Review {
                origin,
                preview,
                ticket,
                combine,
                cursor,
            } if *preview == current => {
                if origin
                    .take()
                    .is_some_and(|id| ui.memory(|memory| memory.has_focus(id)))
                {
                    combine.focus_first(cursor);
                }
                let plan = combine.plan.pair();
                ui.label(
                    TypeStyle::BODY
                        .text(catalogue.report_number(Message::QueueSaveReport, plan.current())),
                );
                if combine.editing() {
                    ocr_difference::details(ui, catalogue, plan, cursor);
                    combine.choose(ui, catalogue, cursor.index);
                }
                let trigger = combine.confirm(ui, catalogue, enabled);
                if let Some(trigger) = trigger {
                    return Some(SaveAction {
                        action: OcrSaveAction::Join {
                            ticket: *ticket,
                            plan: Arc::clone(&combine.plan),
                        },
                        trigger,
                    });
                }
                self.cancel(ui, catalogue);
                return None;
            }
            Self::Choice {
                preview,
                ticket,
                reports,
            } if *preview == current => {
                attachment_controls::status(ui, catalogue, Message::QueueSaveNearby);
                for &target in reports.iter() {
                    if let Some(trigger) = ask(ui, catalogue, target, enabled, false) {
                        return Some(SaveAction {
                            action: OcrSaveAction::Compare {
                                ticket: *ticket,
                                target,
                            },
                            trigger,
                        });
                    }
                }
                Some(*ticket)
            }
            Self::Idle
            | Self::Queued { .. }
            | Self::Waiting { .. }
            | Self::Choice { .. }
            | Self::Review { .. }
            | Self::Joined(_)
            | Self::Notice(_) => None,
        };
        let key = if other.is_some() {
            Message::QueueSaveSeparate
        } else {
            Message::QueueSaveDraft
        };
        let trigger = ui
            .scope_builder(save_scope(ui), |ui| {
                pending_action::guarded(ui, catalogue.label(key), enabled, pending)
            })
            .inner;
        control_focus::retain(ui, &trigger);
        if other.is_some() && self.cancel(ui, catalogue) {
            return None;
        }
        (trigger.clicked() && enabled && !pending && !pending_action::repeated_activation(ui))
            .then_some(SaveAction {
                action: other.map_or(OcrSaveAction::Create, OcrSaveAction::Separate),
                trigger: trigger.id,
            })
    }

    fn cancel(&mut self, ui: &mut Ui, catalogue: &Catalogue) -> bool {
        if attachment_controls::action(ui, catalogue, Message::ReviewCancel, true) {
            *self = Self::Idle;
            crate::shell::wake_up(ui.ctx());
            return true;
        }
        false
    }
}

fn save_scope(ui: &Ui) -> egui::UiBuilder {
    egui::UiBuilder::new().scope_id(ui.make_persistent_id(Message::QueueSaveDraft))
}

fn ask(
    ui: &mut Ui,
    catalogue: &Catalogue,
    target: ReportId,
    enabled: bool,
    pending: bool,
) -> Option<egui::Id> {
    ui.label(TypeStyle::BODY.text(catalogue.report_number(Message::QueueSaveReport, target)));
    let label = catalogue.report_number(Message::QueueJoinCompare, target);
    let id = ui.make_persistent_id((Message::QueueJoinCompare, target.0));
    let button = ui
        .scope_builder(egui::UiBuilder::new().scope_id(id), |ui| {
            pending_action::guarded(ui, &label, enabled, pending)
        })
        .inner;
    control_focus::retain(ui, &button);
    (button.clicked() && !pending_action::repeated_activation(ui)).then_some(button.id)
}
