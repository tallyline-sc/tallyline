// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit status selection from the displayed side's local vocabulary.

use super::{Context, Review};
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::ocr_browser::AgeEditor;
use crate::{attachment_controls, control_focus};
use egui::Ui;
use std::num::NonZeroU8;
use tallyline_reference_data::api::model::StatusLevel;
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_workflows::api::model::{OcrDecision, OcrDraft};

pub(crate) struct Selection {
    pub(crate) id: CommodityId,
    value: NonZeroU8,
    context: Context,
}

impl Selection {
    pub(crate) fn decision(&self) -> OcrDecision<'_> {
        OcrDecision::SetStatus {
            id: self.id,
            value: self.value,
            policy: &self.context.policy,
            snapshot: &self.context.snapshot,
        }
    }
}

#[derive(Default)]
pub(super) struct Picker {
    expanded: Option<CommodityId>,
    request: Option<Box<Selection>>,
}

impl Picker {
    pub(super) fn invalidate(&mut self) {
        self.request = None;
    }
}

fn label(level: &StatusLevel) -> String {
    format!("{} · {}", level.code, level.name)
}

fn levels<'a>(context: Option<&'a Context>, draft: &OcrDraft) -> &'a [StatusLevel] {
    context
        .and_then(|ctx| ctx.snapshot.status_levels())
        .map(|levels| levels.for_side(draft.key.side()))
        .unwrap_or_default()
}

impl Review {
    pub(crate) fn take_status(&mut self) -> Option<Box<Selection>> {
        self.status.request.take()
    }

    pub(crate) fn status_label(&self, draft: &OcrDraft, value: NonZeroU8) -> String {
        levels(self.context.as_ref(), draft)
            .iter()
            .find(|level| level.code == value)
            .map_or_else(|| value.to_string(), label)
    }

    pub(crate) fn status_choices(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        draft: &OcrDraft,
        id: CommodityId,
        age: &mut AgeEditor,
    ) {
        if age.expired(draft) || age.editing {
            self.status.expanded = None;
            return;
        }
        let current = draft.choices.get(&id).and_then(|row| row.status);
        let options = levels(self.context.as_ref(), draft);
        if current.is_some_and(|code| !options.iter().any(|level| level.code == code)) {
            let warning = if options.is_empty() {
                Message::ManualStatusUnavailable
            } else {
                Message::ManualInvalidStatus
            };
            crate::diagnostics::status(ui, &catalogue.manual_commodity(warning, id));
        }
        let Some(trigger) = self.status.disclosure(ui, catalogue, draft, id) else {
            return;
        };
        if current.is_none() {
            ui.label(catalogue.card_field(
                Message::ReviewCardStatus,
                Message::ReviewCardStatusIssue,
                Err(Message::HomeOcrUnset),
            ));
            if options.is_empty() {
                ui.label(catalogue.manual_commodity(Message::ManualStatusUnavailable, id));
            }
        }
        let enabled = !age.pending() && self.status.request.is_none();
        if let Some(context) = &self.context
            && let Some(value) = choice(ui, trigger.id, options, current, enabled)
        {
            self.status.request = Some(Box::new(Selection {
                id,
                value,
                context: context.clone(),
            }));
        } else if current.is_some() && clear(ui, catalogue, id, enabled) {
            age.request = Some(OcrDecision::ClearStatus(id));
        } else {
            return;
        }
        trigger.request_focus();
        control_focus::reveal(ui, &trigger);
    }
}

impl Picker {
    fn disclosure(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        draft: &OcrDraft,
        id: CommodityId,
    ) -> Option<egui::Response> {
        let expanded = self.expanded == Some(id);
        if !expanded {
            self.expanded = None;
        }
        let key = if expanded {
            Message::HomeOcrHideStatus
        } else {
            Message::HomeOcrEditStatus
        };
        let scope = ui.make_persistent_id((Message::HomeOcrEditStatus, draft.id.0, id.0));
        let trigger = attachment_controls::disclosure_response(
            ui,
            scope,
            catalogue.manual_commodity(key, id),
            expanded,
        );
        if trigger.clicked() {
            self.expanded = (!expanded).then_some(id);
            ui.ctx().request_repaint();
        }
        (self.expanded == Some(id)).then_some(trigger)
    }
}

fn choice(
    ui: &mut Ui,
    scope: egui::Id,
    options: &[StatusLevel],
    current: Option<NonZeroU8>,
    enabled: bool,
) -> Option<NonZeroU8> {
    let mut clicked = None;
    for level in options {
        let selected = Some(level.code) == current;
        let response = ui
            .scope_builder(
                egui::UiBuilder::new().scope_id(scope.with(level.code)),
                |ui| {
                    ui.add_enabled(
                        enabled && !selected,
                        egui::Button::new(tallyline_egui::button_text(label(level)))
                            .selected(selected)
                            .wrap(),
                    )
                },
            )
            .inner;
        control_focus::retain(ui, &response);
        if response.clicked() {
            clicked = Some(level.code);
        }
    }
    clicked
}

fn clear(ui: &mut Ui, catalogue: &Catalogue, id: CommodityId, enabled: bool) -> bool {
    let text = catalogue.manual_commodity(Message::HomeOcrClearStatus, id);
    let response = ui.add_enabled(
        enabled,
        egui::Button::new(tallyline_egui::button_text(text)).wrap(),
    );
    control_focus::retain(ui, &response);
    response.clicked()
}
