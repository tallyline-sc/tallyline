// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Workspace guidance for local screenshot drafts.

use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::{manual_views, shell_metrics};
use tallyline_egui::{Panel, TypeStyle, symbols};
use tallyline_reference_data::api::model::ReferenceSnapshot;
use tallyline_reporting::api::model::{AttachmentTime, ManualAttachment, Report};

pub(super) fn show(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    ui.heading(TypeStyle::HEADING_1.text(catalogue.label(Message::HomeTitle)));
    let theme = crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
    let count = state.captures.queue().entries().len();
    if count > 0 {
        let response = action_button(ui, Message::HomeImports, &catalogue.imported_images(count));
        state.focused_imports = response.has_focus().then_some(response.id);
        if response.clicked() {
            state.show_submission_queue();
            state.captures.focus_queue(ui);
        }
    }
    crate::ocr_view::show(ui, state, catalogue);
    let has_screenshots = state
        .manual()
        .reports
        .iter()
        .any(|report| report.attachment().is_some());
    let title = if has_screenshots {
        Message::HomeScreenshots
    } else if state.manual().ready {
        Message::HomeNoScreenshots
    } else {
        state.manual().notice.unwrap_or(Message::HomeLoading)
    };
    let title = catalogue.label(title);
    ui.scope_builder(
        egui::UiBuilder::new()
            .scope_id(ui.make_persistent_id(Message::HomeTitle))
            .accessibility_role(egui::accesskit::Role::Region)
            .accessibility_label(title),
        |ui| {
            ui.add(Panel {
                theme,
                content: &mut |ui| {
                    ui.set_width(ui.available_width());
                    if has_screenshots {
                        ui.heading(TypeStyle::HEADING_2.text(title));
                        screenshot_drafts(ui, state, catalogue);
                        return;
                    }
                    ui.vertical_centered(|ui| {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::Vec2::splat(shell_metrics::EMPTY_STATE_ICON),
                            egui::Sense::hover(),
                        );
                        symbols::INBOX.paint(ui.painter(), rect, ui.visuals().text_color());
                        ui.heading(TypeStyle::HEADING_2.text(title));
                        next_step(ui, state, catalogue);
                    });
                },
            });
        },
    );
}

fn screenshot_drafts(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    let mut resume = None;
    let mut needs_editor = false;
    let mut drafts = state
        .manual()
        .reports
        .iter()
        .filter_map(|report| report.attachment().map(|attachment| (report, attachment)));
    for (report, attachment) in drafts.by_ref().take(shell_metrics::DRAFTS_PER_PAGE) {
        ui.separator();
        let status = catalogue.label(screenshot_status(attachment));
        if can_resume(state, report) {
            let response = manual_views::resume_button(ui, report, catalogue);
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(status));
            if response.clicked() {
                resume = Some(report.id());
            }
        } else {
            needs_editor = true;
            ui.label(TypeStyle::BODY.text(manual_views::draft_label(
                report,
                catalogue,
                Message::HomeDraft,
            )));
        }
        ui.label(TypeStyle::BODY.text(status));
    }
    if drafts.next().is_some() {
        ui.label(TypeStyle::BODY.text(catalogue.label(Message::HomeMoreDrafts)));
    } else if needs_editor {
        ui.label(TypeStyle::BODY.text(catalogue.label(Message::HomeChooseDraft)));
    }
    if let Some(id) = resume {
        if state.manual().selected != Some(id) {
            state.manual_mut().select(id);
        }
        state.show_manual();
    }
    let action = Message::HomeManualAction;
    if action_button(ui, action, catalogue.label(action)).clicked() {
        state.show_manual();
    }
}

fn screenshot_status(attachment: ManualAttachment) -> Message {
    if !attachment.preview_confirmed() || attachment.working_copy().is_none() {
        Message::HomeCheckRegion
    } else if matches!(attachment.time(), AttachmentTime::ImportedFile(_)) {
        Message::HomeCheckTime
    } else {
        Message::HomeConfirmed
    }
}

fn can_resume(state: &ShellState, report: &Report) -> bool {
    let editor = state.manual();
    editor.selected == Some(report.id())
        || (!state.submission_busy()
            && !state.dialogs().manual_confirmation_open()
            && editor.can_open_draft(report.key()))
}

fn next_step(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    let has_drafts = !state.manual().reports.is_empty();
    let has_terminal = state
        .reference_snapshot()
        .is_some_and(ReferenceSnapshot::has_selectable_terminal);
    let (hint, action, open): (_, _, fn(&mut ShellState)) = if has_drafts {
        (
            Message::HomeResumeHint,
            Message::HomeManualAction,
            ShellState::show_manual,
        )
    } else if !has_terminal {
        (
            Message::HomeReferenceHint,
            Message::HomeReferenceAction,
            ShellState::show_reference,
        )
    } else {
        (
            Message::HomeManualHint,
            Message::HomeManualAction,
            ShellState::show_manual,
        )
    };
    ui.label(TypeStyle::BODY.text(catalogue.label(hint)));
    if action_button(ui, action, catalogue.label(action)).clicked() {
        open(state);
    }
}

fn action_button(ui: &mut egui::Ui, action: Message, label: &str) -> egui::Response {
    let response = ui
        .scope_builder(
            egui::UiBuilder::new().scope_id(ui.make_persistent_id(action)),
            |ui| ui.add(egui::Button::new(tallyline_egui::button_text(label)).wrap()),
        )
        .inner;
    crate::control_focus::retain(ui, &response);
    response
}
