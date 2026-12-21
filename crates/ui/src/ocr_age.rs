// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Time decisions for one saved OCR draft, evaluated at the worker's last check.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::manual_input::Issue;
use crate::ocr_browser::AgeEditor;
use crate::{
    attachment_controls, control_focus, folder_preview, pending_action, shell_content, status_line,
};
use egui::{Id, Key, Response, Ui, UiBuilder};
use std::time::Duration;
use tallyline_egui::{Theme, symbols};
use tallyline_shared_kernel::api::model::{
    AgeValidity, CivilTime, ObservationAgeSettings, Timestamp,
};
use tallyline_workflows::api::model::{OcrDecision, OcrDraft};

pub(super) fn show(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    draft: &OcrDraft,
    editor: &mut AgeEditor,
    settings: ObservationAgeSettings,
    correcting: bool,
) {
    let id = ui.make_persistent_id((Message::HomeOcrAgeRequired, draft.id.0));
    ui.scope_builder(UiBuilder::new().scope_id(id), |ui| {
        if let Some(earlier) = &draft.review.earlier {
            ui.strong(catalogue.at_time(Message::HomeOcrEarlier, earlier.time));
            shell_content::saved_version(ui, &earlier.version, catalogue, theme);
        }
        let validity = draft.observation_age(settings, editor.checked);
        let notice = status(
            ui,
            catalogue,
            theme,
            draft,
            validity,
            settings,
            editor.checked,
        );
        if validity != AgeValidity::TooOld && !correcting {
            controls(
                ui,
                catalogue,
                theme,
                draft,
                editor,
                (validity == AgeValidity::Unconfirmed).then_some((notice, settings)),
            );
        }
        if editor.saving_version() {
            attachment_controls::status(ui, catalogue, Message::HomeOcrVersionSaving);
        } else if let Some(message) = editor.saving_approval() {
            attachment_controls::status(ui, catalogue, message);
        } else if editor.pending() {
            attachment_controls::status(ui, catalogue, Message::HomeOcrSavingTime);
        } else if let Some(message) = editor.failure(catalogue) {
            crate::diagnostics::status(ui, &message);
        }
    });
}

fn controls(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    draft: &OcrDraft,
    editor: &mut AgeEditor,
    confirm: Option<(Id, ObservationAgeSettings)>,
) {
    let was_editing = editor.editing;
    let previous = editor.action_focus.take();
    let toggle = change_time(ui, catalogue, editor);
    if editor.editing {
        let field = input(ui, catalogue, editor, !was_editing);
        edit(ui, catalogue, theme, draft, editor, [field.id, toggle.id]);
        if !editor.editing {
            toggle.request_focus();
        }
    } else if let Some((notice, settings)) = confirm
        && !was_editing
    {
        let button = action(ui, catalogue, editor, Message::HomeOcrConfirmAge, &[notice]);
        if !editor.pending() && button.clicked() && !pending_action::repeated_activation(ui) {
            editor.request = Some(OcrDecision::ConfirmAge(settings));
        }
    }
    if let Some(id) = previous
        && editor.action_focus != Some(id)
        && ui.memory(|memory| memory.focused() == Some(id))
    {
        toggle.request_focus();
        control_focus::reveal(ui, &toggle);
    }
}

fn status(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    draft: &OcrDraft,
    validity: AgeValidity,
    settings: ObservationAgeSettings,
    checked: Timestamp,
) -> Id {
    if validity == AgeValidity::Confirmed
        && let Some(last) = settings
            .next_change(draft.observation_time(), draft.review.age, checked)
            .and_then(|next| next.checked_sub(Duration::from_millis(1)))
    {
        let text = catalogue.at_time(Message::HomeOcrAgeUntil, last);
        return status_line::announce(ui, &text, symbols::CIRCLE_CHECK, "success-fg", theme).id;
    }
    let status = match validity {
        AgeValidity::Fresh => Message::HomeOcrFresh,
        AgeValidity::Confirmed => Message::HomeOcrAgeConfirmed,
        AgeValidity::Unconfirmed if draft.review.age.is_some() => Message::HomeOcrAgeExpired,
        AgeValidity::Unconfirmed => Message::HomeOcrAgeRequired,
        AgeValidity::TooOld => Message::QueueObservationTooOld,
        AgeValidity::Future => Message::QueueObservationInFuture,
    };
    let (icon, tone) = match validity {
        AgeValidity::Fresh => (symbols::CLOCK, "text-secondary"),
        AgeValidity::Confirmed => (symbols::CIRCLE_CHECK, "success-fg"),
        AgeValidity::Unconfirmed => (symbols::CLOCK_QUESTION, "caution-fg"),
        AgeValidity::TooOld | AgeValidity::Future => (symbols::CLOCK_OFF, "critical-fg"),
    };
    status_line::announce(ui, catalogue.label(status), icon, tone, theme).id
}

fn action(
    ui: &mut Ui,
    catalogue: &Catalogue,
    editor: &mut AgeEditor,
    key: Message,
    descriptions: &[Id],
) -> Response {
    let button = ui
        .scope_builder(
            UiBuilder::new().scope_id(ui.make_persistent_id(key)),
            |ui| pending_action::button(ui, catalogue.label(key), editor.pending(), descriptions),
        )
        .inner;
    control_focus::retain(ui, &button);
    editor.action_focus = button.has_focus().then_some(button.id);
    button
}

fn change_time(ui: &mut Ui, catalogue: &Catalogue, editor: &mut AgeEditor) -> Response {
    let key = if editor.editing {
        Message::HomeOcrCancelTime
    } else {
        Message::HomeOcrChangeTime
    };
    let id = ui.make_persistent_id(Message::HomeOcrChangeTime);
    let button = ui
        .scope_builder(UiBuilder::new().scope_id(id), |ui| {
            pending_action::button(ui, catalogue.label(key), editor.pending(), &[])
        })
        .inner;
    control_focus::retain(ui, &button);
    if button.clicked() && !editor.pending() && !pending_action::repeated_activation(ui) {
        if editor.editing {
            cancel(ui, editor);
        } else {
            editor.editing = true;
        }
    }
    button
}

fn input(ui: &mut Ui, catalogue: &Catalogue, editor: &mut AgeEditor, opening: bool) -> Response {
    let id = ui.make_persistent_id(Message::HomeOcrTimeInput);
    let field = ui
        .scope_builder(UiBuilder::new().scope_id(id), |ui| {
            if editor.pending() {
                ui.disable();
            }
            folder_preview::utc_input(
                ui,
                catalogue,
                &mut editor.input,
                Message::HomeOcrTimeInput,
                Message::HomeOcrTimeFormat,
            )
        })
        .inner;
    if opening {
        field.request_focus();
        control_focus::reveal(ui, &field);
    }
    field
}

fn edit(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    draft: &OcrDraft,
    editor: &mut AgeEditor,
    [field, toggle]: [Id; 2],
) {
    let candidate = folder_preview::calendar_second(&editor.input)
        .map(CivilTime::as_utc)
        .filter(|&time| time < draft.observation_time());
    let warning = age_warning(ui, catalogue, theme, candidate, editor.checked);
    let warned = editor.warned;
    editor.warned = warning.and(candidate);
    let apply = action(
        ui,
        catalogue,
        editor,
        Message::HomeOcrApplyTime,
        warning.as_slice(),
    );
    if editor.pending() {
        return;
    }
    if pending_action::escaped(ui, [field, toggle, apply.id]) {
        cancel(ui, editor);
        return;
    }
    let enter = ui.memory(|memory| memory.had_focus_last_frame(field))
        && ui.input(|events| events.modifiers.is_none() && events.key_pressed(Key::Enter));
    if (apply.clicked() || enter) && !pending_action::repeated_activation(ui) {
        if let Some(time) = candidate {
            if warning.is_none() {
                editor.request = Some(OcrDecision::ObserveEarlier(time));
            } else if !enter && warned == Some(time) {
                editor.request = Some(OcrDecision::RecordExpired(time));
            }
            if enter {
                apply.request_focus();
                control_focus::reveal(ui, &apply);
                editor.action_focus = Some(apply.id);
            }
        } else {
            editor.error = true;
            ui.memory_mut(|memory| memory.request_focus(field));
        }
    }
    editor.error &= candidate.is_none();
    if editor.error {
        Issue::new(field, Message::HomeOcrTimeInvalid).show(ui, catalogue, theme, None);
    }
}

fn age_warning(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    candidate: Option<Timestamp>,
    checked: Timestamp,
) -> Option<Id> {
    let cutoff = ObservationAgeSettings::hard_cutoff(checked)?;
    if candidate? >= cutoff {
        return None;
    }
    let text = catalogue.label(Message::HomeOcrTimeTooOld);
    Some(status_line::announce(ui, text, symbols::CLOCK_OFF, "critical-fg", theme).id)
}

fn cancel(ui: &Ui, editor: &mut AgeEditor) {
    editor.editing = false;
    editor.input.clear();
    editor.warned = None;
    editor.error = false;
    ui.ctx().request_repaint();
}
