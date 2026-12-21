// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved version evidence and the last observed version in the same environment.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::ocr_browser::Rows;
use crate::shell_content::CapturePanel;
use crate::{control_focus, pending_action, status_line};
use egui::Ui;
use tallyline_egui::{Theme, symbols};
use tallyline_workflows::api::model::{GroupVersion, OcrDraft, OcrVersionState, VersionComparison};

pub(super) fn show(
    ui: &mut Ui,
    catalogue: &Catalogue,
    draft: &OcrDraft,
    captures: &CapturePanel,
    theme: Theme,
    rows: &mut Rows,
) {
    if captures.observation_rejected() {
        crate::attachment_controls::status(ui, catalogue, Message::QueueCaptureRejected);
    }
    let queue = captures.queue();
    let state = queue.version_state(draft);
    let saved = draft.saved_version();
    let confirmed = matches!(state, OcrVersionState::Confirmed(_));
    if !confirmed
        || matches!(
            saved,
            GroupVersion::Certain(_) | GroupVersion::Provisional(_)
        )
    {
        saved_evidence(ui, catalogue, theme, saved);
    }
    if !confirmed {
        evidence(ui, catalogue, theme, queue.compare_version(draft));
    }
    let text = |key, label| catalogue.capture_version(key, label, None);
    match state {
        OcrVersionState::Choose(choice)
            if !captures.observation_rejected()
                && !rows.age.expired(draft)
                && !rows.age.editing
                && !rows.correction.active() =>
        {
            let help = status_line::announce(
                ui,
                catalogue.label(Message::HomeOcrVersionChoice),
                symbols::TAG_QUESTION,
                "caution-fg",
                theme,
            );
            let label = text(Message::HomeOcrVersionUse, choice.label().as_str());
            let editor = &mut rows.age;
            let scope = ui.make_persistent_id((
                Message::HomeOcrVersionUse,
                draft.id.0,
                choice.since().millis(),
            ));
            let response = ui
                .scope_builder(egui::UiBuilder::new().scope_id(scope), |ui| {
                    pending_action::button(ui, &label, editor.pending(), &[help.id])
                })
                .inner;
            control_focus::retain(ui, &response);
            if response.clicked() && !editor.pending() && !pending_action::repeated_activation(ui) {
                editor.version = Some(choice.into());
                editor.version_focus = response.has_focus().then_some(response.id);
                crate::shell::wake_up(ui.ctx());
            }
        }
        OcrVersionState::Confirmed(label) => {
            let value = text(Message::HomeOcrVersionSelected, label.as_str());
            status_line::announce(ui, &value, symbols::TAG, "info-fg", theme);
        }
        OcrVersionState::Obsolete(label) => {
            let value = text(Message::HomeOcrVersionObsolete, label.as_str());
            status_line::announce(ui, &value, symbols::TAG_OFF, "critical-fg", theme);
        }
        OcrVersionState::Current(label) if matches!(saved, GroupVersion::Provisional(_)) => {
            let value = text(Message::HomeOcrVersionResolved, label.as_str());
            status_line::announce(ui, &value, symbols::TAG, "info-fg", theme);
        }
        OcrVersionState::Current(_)
        | OcrVersionState::Provisional(_)
        | OcrVersionState::Waiting
        | OcrVersionState::Unknown
        | OcrVersionState::Unpublished
        | OcrVersionState::Choose(_) => {}
    }
}

fn saved_evidence(ui: &mut Ui, catalogue: &Catalogue, theme: Theme, saved: GroupVersion<'_>) {
    let (label, icon, tone) = match saved {
        GroupVersion::Unknown => (
            catalogue.label(Message::HomeOcrVersionUnknown).to_owned(),
            symbols::TAG_OFF,
            "critical-fg",
        ),
        GroupVersion::Uncertain => (
            catalogue.label(Message::HomeOcrVersionCheck).to_owned(),
            symbols::TAG_QUESTION,
            "caution-fg",
        ),
        GroupVersion::Provisional(version) => (
            catalogue.capture_version(Message::HomeOcrVersionProvisional, version.as_str(), None),
            symbols::TAG,
            "info-fg",
        ),
        GroupVersion::Certain(version) => (
            catalogue.capture_version(Message::HomeOcrVersionSaved, version.as_str(), None),
            symbols::TAG,
            "text-secondary",
        ),
    };
    status_line::announce(ui, &label, icon, tone, theme);
}

fn evidence(ui: &mut Ui, catalogue: &Catalogue, theme: Theme, comparison: VersionComparison<'_>) {
    match comparison {
        VersionComparison::Waiting => {
            crate::attachment_controls::status(ui, catalogue, Message::HomeOcrVersionWaiting);
        }
        VersionComparison::Unpublished => {
            status_line::announce(
                ui,
                catalogue.label(Message::HomeOcrVersionUnavailable),
                symbols::TAG_OFF,
                "critical-fg",
                theme,
            );
        }
        VersionComparison::Changed(version) => {
            let text =
                catalogue.capture_version(Message::HomeOcrVersionChanged, version.as_str(), None);
            status_line::announce(ui, &text, symbols::TAG_QUESTION, "caution-fg", theme);
        }
        VersionComparison::Matches | VersionComparison::Unresolved => {}
    }
}
