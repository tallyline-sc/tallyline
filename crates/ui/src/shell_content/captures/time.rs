// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit confirmation of uncertain file timestamps.

use super::{ImageCard, Selection, choice, status};
use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::manual_input::Issue;
use crate::{attachment_controls, control_focus, folder_preview, pending_action, status_line};
use egui::{Id, Key, Response, Ui, UiBuilder};
use tallyline_capture::api::model::CaptureTimeSource;
use tallyline_egui::{Theme, symbols};
use tallyline_game::api::model::CaptureInstant;
use tallyline_shared_kernel::api::model::{CivilTime, Timestamp};

#[derive(Default)]
pub(super) struct Editor {
    input: String,
    invalid: bool,
}

impl ImageCard<'_> {
    pub(super) fn time_choice(
        &mut self,
        ui: &mut Ui,
        theme: Theme,
        stopped: bool,
    ) -> Option<Selection> {
        let time = self.image.time;
        if !matches!(
            time.source(),
            CaptureTimeSource::FileName | CaptureTimeSource::FileMtime
        ) || !matches!(time.instant(), CaptureInstant::Uncertain(_))
        {
            *self.time_editor = None;
            return None;
        }
        if !self.choices.show(
            ui,
            self.catalogue,
            theme,
            self.image.id,
            self.number,
            choice::Subject::Time,
        ) {
            return None;
        }
        if stopped {
            status(ui, self.catalogue.label(Message::QueueTimeExhausted));
            return None;
        }
        if let Some(at) = self.choices.expired(self.image.id) {
            return expired_time(ui, self.catalogue, theme, at);
        }
        let editing = self.time_editor.is_some();
        let label = if editing {
            Message::HomeOcrCancelTime
        } else {
            Message::HomeOcrChangeTime
        };
        let toggle = attachment_controls::button(
            ui,
            self.catalogue,
            Message::HomeOcrChangeTime,
            label,
            true,
        );
        let repeated = pending_action::repeated_activation(ui);
        if !editing {
            if self.review_time {
                toggle.request_focus();
                control_focus::reveal(ui, &toggle);
                return None;
            }
            if !toggle.clicked() || repeated {
                return attachment_controls::action(
                    ui,
                    self.catalogue,
                    Message::QueueCaptureConfirmTime,
                    true,
                )
                .then_some(Selection::Time(time.timestamp()))
                .filter(|_| !repeated);
            }
            *self.time_editor = Some(Editor::default());
        }
        let editor = self.time_editor.as_mut()?;
        let field = editor.field(ui, self.catalogue, !editing || self.review_time);
        let save = attachment_controls::button(
            ui,
            self.catalogue,
            Message::HomeOcrApplyTime,
            Message::HomeOcrApplyTime,
            true,
        );
        if editing
            && (!repeated && toggle.clicked()
                || pressed(ui, Key::Escape, &[field.id, save.id, toggle.id]))
        {
            *self.time_editor = None;
            toggle.request_focus();
            control_focus::reveal(ui, &toggle);
            ui.ctx().request_repaint();
            return None;
        }
        let submit =
            editing && !repeated && (save.clicked() || pressed(ui, Key::Enter, &[field.id]));
        editor.submit(ui, self.catalogue, theme, &field, time.timestamp(), submit)
    }
}

fn expired_time(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    at: Timestamp,
) -> Option<Selection> {
    let text = catalogue.at_time(Message::QueueTimeExpired, at);
    let warning = status_line::announce(ui, &text, symbols::CLOCK_OFF, "critical-fg", theme);
    let review = attachment_controls::button(
        ui,
        catalogue,
        Message::QueueTimeReview,
        Message::QueueTimeReview,
        true,
    );
    let keep = attachment_controls::button(
        ui,
        catalogue,
        Message::QueueTimeKeep,
        Message::QueueTimeKeep,
        true,
    );
    ui.ctx().accesskit_node_builder(keep.id, |node| {
        node.push_described_by(warning.id.accesskit_id());
    });
    if review.clicked() || pressed(ui, Key::Escape, &[keep.id, review.id]) {
        return Some(Selection::ReviewTime);
    }
    (keep.clicked() && !pending_action::repeated_activation(ui)).then_some(Selection::Time(at))
}

impl Editor {
    fn field(&mut self, ui: &mut Ui, catalogue: &Catalogue, opening: bool) -> Response {
        let id = ui.make_persistent_id(Message::QueueCaptureTimeInput);
        let field = ui
            .scope_builder(UiBuilder::new().scope_id(id), |ui| {
                folder_preview::utc_input(
                    ui,
                    catalogue,
                    &mut self.input,
                    Message::QueueCaptureTimeInput,
                    Message::QueueCaptureTimeFormat,
                )
            })
            .inner;
        if opening {
            field.request_focus();
            control_focus::reveal(ui, &field);
        }
        field
    }

    fn submit(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        theme: Theme,
        field: &Response,
        suggested: Timestamp,
        submit: bool,
    ) -> Option<Selection> {
        let earlier = folder_preview::calendar_second(&self.input)
            .map(CivilTime::as_utc)
            .filter(|&time| time < suggested);
        if let Some(at) = earlier {
            self.invalid = false;
            return submit.then_some(Selection::Time(at));
        }
        if submit {
            self.invalid = true;
            field.request_focus();
            control_focus::reveal(ui, field);
        }
        if self.invalid {
            Issue::new(field.id, Message::QueueCaptureTimeInvalid).show(ui, catalogue, theme, None);
        }
        None
    }
}

fn pressed(ui: &Ui, key: Key, controls: &[Id]) -> bool {
    ui.is_enabled()
        && ui.input(|events| events.modifiers.is_none() && events.key_pressed(key))
        && ui.memory(|memory| {
            memory.allows_interaction(ui.layer_id())
                && controls.iter().any(|&id| memory.had_focus_last_frame(id))
        })
}
