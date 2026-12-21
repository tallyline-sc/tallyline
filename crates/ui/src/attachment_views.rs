// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Full-size private region review and explicit local attachment actions.

use crate::api::model::{ManualAttachmentAction, ManualAttachmentCommand, ManualCommand};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use tallyline_reporting::api::AttachmentEdit;
use tallyline_reporting::api::model::{AttachmentRegion, AttachmentTime};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{AccountState, ScreenshotPolicy};
use tallyline_workflows::api::{
    ManualAttachmentBlock, ManualAttachmentFailure, ManualAttachmentInputFailure,
};

/// Draws explicit source selection, source-scale private preview, time and dated account policy.
/// Image decoding, persistence and release-related evidence checks run only on the bounded app worker.
pub fn show_manual_attachment_editor(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    account: &AccountState,
) {
    if !state.manual().attachment.crop.active()
        && crate::attachment_corners::show(ui, state, catalogue)
    {
        return;
    }
    let Some(report) = state.manual().selected().cloned() else {
        return;
    };
    ui.separator();
    ui.heading(catalogue.label(Message::AttachmentTitle));
    ui.label(catalogue.label(Message::AttachmentInstructions));
    let stale = state
        .manual()
        .attachment
        .preview
        .as_ref()
        .is_some_and(|preview| {
            state.manual().attachment.preview_report != Some(report.id())
                || report
                    .attachment()
                    .is_none_or(|attachment| attachment.binding() != preview.binding())
        });
    if stale {
        state.manual_mut().attachment.clear_preview();
    }
    if state
        .manual()
        .attachment
        .policy
        .as_ref()
        .is_none_or(|(identity, _)| identity != account)
    {
        state.manual_mut().attachment.readiness = None;
    }
    policy(ui, state, catalogue, account);
    if let Some(failure) = state.manual().attachment.failure {
        ui.label(catalogue.label(crate::attachment_controls::failure_key(failure)));
    }
    if let Some(readiness) = state.manual().attachment.readiness {
        ui.label(catalogue.label(match readiness {
            Ok(()) => Message::AttachmentReady,
            Err(ManualAttachmentBlock::PolicyUnavailable) => Message::AttachmentPolicyUnavailable,
            Err(ManualAttachmentBlock::ImageRequired) => Message::AttachmentRequiredMissing,
            Err(ManualAttachmentBlock::PreviewUnconfirmed) => Message::AttachmentPreviewUnconfirmed,
            Err(ManualAttachmentBlock::TimeUncertain) => Message::AttachmentTimeUncertain,
            Err(ManualAttachmentBlock::WorkingCopyMissingOrChanged) => {
                Message::AttachmentMissingOrChanged
            }
        }));
    }
    ui.add_enabled_ui(!state.manual().busy, |ui| {
        if !state.manual().attachment.crop.active() {
            ui.push_id(report.id().0, |ui| select(ui, state, catalogue));
        }
        if let Some(attachment) = report.attachment() {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::AttachmentObserved),
                format_time(report.observed_at(), catalogue)
            ));
            ui.label(catalogue.label(match attachment.time() {
                AttachmentTime::ImportedFile(_) => Message::AttachmentTimeUncertain,
                AttachmentTime::User(_) => Message::AttachmentTimeUser,
            }));
            if state.manual().attachment.crop.active() {
                preview(ui, state, catalogue);
                return;
            }
            let mut edit = None;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(tallyline_egui::button_text(
                        catalogue.label(Message::AttachmentView),
                    ))
                    .clicked()
                {
                    edit = Some(ManualAttachmentAction::View);
                }
                if ui
                    .button(tallyline_egui::button_text(
                        catalogue.label(Message::AttachmentRemove),
                    ))
                    .clicked()
                {
                    edit = Some(ManualAttachmentAction::Edit(AttachmentEdit::Remove));
                }
            });
            if let Some(edit) = edit {
                queue(state, edit);
            }
            observation_time(ui, state, catalogue, report.observed_at());
            preview(ui, state, catalogue);
        }
    });
}

fn observation_time(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    latest: Timestamp,
) {
    let label = catalogue.label(Message::AttachmentTimeInput);
    ui.label(label);
    let editor = &mut state.manual_mut().attachment;
    let input = ui.add(egui::TextEdit::singleline(&mut editor.time).id_salt("attachment-time"));
    input.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, input.enabled(), label));
    crate::control_focus::reveal(ui, &input);
    let confirm = ui.button(tallyline_egui::button_text(
        catalogue.label(Message::AttachmentConfirmTime),
    ));
    crate::control_focus::reveal(ui, &confirm);
    if !confirm.clicked() && !editor.invalid_time {
        return;
    }
    let time = editor
        .time
        .trim()
        .parse::<u64>()
        .ok()
        .map(Timestamp::from_seconds);
    let Some(time) = time.filter(|time| *time <= latest) else {
        editor.invalid_time = true;
        let theme = crate::api::resolve_theme(state.settings().theme(), ui.ctx().system_theme());
        crate::manual_input::Issue::new(input.id, Message::AttachmentInvalidTime)
            .show(ui, catalogue, theme, None);
        return;
    };
    editor.invalid_time = false;
    if confirm.clicked() {
        queue(
            state,
            ManualAttachmentAction::Edit(AttachmentEdit::ConfirmTime(time)),
        );
    }
}

fn policy(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    account: &AccountState,
) {
    let policy = state
        .manual()
        .attachment
        .policy
        .as_ref()
        .filter(|(identity, _)| identity == account)
        .map(|(_, policy)| *policy);
    match policy {
        Some(Ok(ScreenshotPolicy::Required { observed_at })) => {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::AttachmentRequiredSince),
                format_time(observed_at, catalogue)
            ));
            if ui
                .add_enabled(
                    !state.manual().busy,
                    egui::Button::new(tallyline_egui::button_text(
                        catalogue.label(Message::AttachmentTryWithout),
                    )),
                )
                .clicked()
            {
                queue(
                    state,
                    ManualAttachmentAction::TryWithoutScreenshot(account.clone()),
                );
            }
        }
        Some(Err(_)) => {
            ui.label(catalogue.label(Message::AttachmentPolicyUnavailable));
        }
        Some(Ok(ScreenshotPolicy::Unknown)) | None => {
            ui.label(catalogue.label(Message::AttachmentPolicyUnknown));
        }
    }
    if ui
        .add_enabled(
            !state.manual().busy,
            egui::Button::new(tallyline_egui::button_text(
                catalogue.label(Message::AttachmentCheck),
            )),
        )
        .clicked()
    {
        queue(
            state,
            ManualAttachmentAction::RefreshPolicy(account.clone()),
        );
    }
    if policy.is_none()
        && state.manual().attachment.failure.is_none()
        && matches!(account, AccountState::Validated { .. })
        && !state.manual().busy
    {
        queue(
            state,
            ManualAttachmentAction::RefreshPolicy(account.clone()),
        );
    }
}
fn select(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    let attachment = &mut state.manual_mut().attachment;
    if ui.is_enabled()
        && let Some(file) = ui.input(|input| input.raw.dropped_files.last().cloned())
    {
        attachment.source_changed();
        match file.path().to_str() {
            Some(path) => path.clone_into(&mut attachment.source),
            None => {
                attachment.source.clear();
                attachment.failure = Some(ManualAttachmentFailure::Input(
                    ManualAttachmentInputFailure::Unavailable,
                ));
            }
        }
    }
    let label = catalogue.label(Message::AttachmentSource);
    let caption = ui.label(label);
    let input =
        ui.add(egui::TextEdit::singleline(&mut attachment.source).id_salt("attachment-source"));
    input.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, input.enabled(), label));
    crate::control_focus::retain_labelled(ui, &input, &caption);
    if input.changed() {
        attachment.source_changed();
    }
    let before = attachment.rectangle;
    ui.horizontal_wrapped(|ui| {
        let labels = [
            Message::AttachmentX,
            Message::AttachmentY,
            Message::AttachmentWidth,
            Message::AttachmentHeight,
        ];
        for (value, key) in attachment.rectangle.iter_mut().zip(labels) {
            crate::attachment_controls::pixel_input(ui, catalogue, key, value, u32::MAX);
        }
    });
    if attachment.rectangle != before {
        attachment.source_changed();
    }
    if attachment.selection_edited()
        && ui
            .button(tallyline_egui::button_text(
                catalogue.label(Message::AttachmentDiscardSource),
            ))
            .clicked()
    {
        attachment.discard_selection();
    }
    let [x, y, width, height] = attachment.rectangle;
    let region = AttachmentRegion::new(x, y, width, height).ok();
    if ui
        .add_enabled(
            region.is_some() && !state.manual().attachment.source.trim().is_empty(),
            egui::Button::new(tallyline_egui::button_text(
                catalogue.label(Message::AttachmentPrepare),
            )),
        )
        .clicked()
        && let Some(region) = region
    {
        queue(
            state,
            ManualAttachmentAction::Prepare {
                source: state.manual().attachment.source.clone(),
                region,
            },
        );
    }
}
fn preview(ui: &mut egui::Ui, state: &mut ShellState, catalogue: &Catalogue) {
    let attachment = &mut state.manual_mut().attachment;
    let Some(preview) = &attachment.preview else {
        return;
    };
    let side = ui.input(|input| input.max_texture_side);
    if attachment
        .image
        .as_ref()
        .is_none_or(|image| !image.fits(side))
    {
        attachment.image =
            crate::attachment_image::AttachmentImage::load(ui.ctx(), preview.raster(), side);
    }
    let Some(image) = &attachment.image else {
        ui.label(catalogue.label(Message::AttachmentPreviewUnavailable));
        attachment.crop.cancel_control(ui, catalogue);
        return;
    };
    if let Some(action) = attachment.crop.show(ui, catalogue, image, preview) {
        queue(state, action);
    }
}
fn queue(state: &mut ShellState, action: ManualAttachmentAction) {
    if let Some(report) = state.manual().selected() {
        let command = ManualAttachmentCommand {
            id: report.id(),
            expected: report.version(),
            action,
        };
        state.manual_mut().queue(ManualCommand::Attachment(command));
    }
}
#[must_use]
pub(crate) fn format_time(at: Timestamp, catalogue: &Catalogue) -> String {
    format_utc(at, catalogue, 0)
}

#[must_use]
pub(crate) fn format_precise_time(at: Timestamp, catalogue: &Catalogue) -> String {
    const MILLIS_PER_SECOND: u128 = 1_000;
    format_utc(at, catalogue, at.millis() % MILLIS_PER_SECOND)
}

fn format_utc(at: Timestamp, catalogue: &Catalogue, millis: u128) -> String {
    let seconds = u128::from(at.seconds());
    let days = seconds / 86_400 + 135_140;
    let mut year = 1600 + days / 146_097 * 400;
    let mut day = days % 146_097;
    loop {
        let length = if leap(year) { 366 } else { 365 };
        if day < length {
            break;
        }
        day -= length;
        year += 1;
    }
    let mut month = 1;
    for length in [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if day < length {
            break;
        }
        day -= length;
        month += 1;
    }
    let day = day + 1;
    let hour = seconds % 86_400 / 3600;
    let minute = seconds % 3600 / 60;
    let second = seconds % 60;
    let fraction = if millis == 0 {
        String::new()
    } else {
        let separator = if catalogue.is_german() { ',' } else { '.' };
        format!("{separator}{millis:03}")
    };
    if catalogue.is_german() {
        format!("{day:02}.{month:02}.{year:04} {hour:02}:{minute:02}:{second:02}{fraction} UTC")
    } else {
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}{fraction} UTC")
    }
}
fn leap(year: u128) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

#[cfg(test)]
mod tests {
    use super::{Catalogue, Timestamp};

    #[test]
    fn language_changes_the_calendar_order_and_preserves_utc_across_leap_day() {
        let english = Catalogue::english().expect("English messages");
        let german = Catalogue::german().expect("German messages");
        for (seconds, iso, localised) in [
            (0, "1970-01-01 00:00:00 UTC", "01.01.1970 00:00:00 UTC"),
            (
                1_709_251_198,
                "2024-02-29 23:59:58 UTC",
                "29.02.2024 23:59:58 UTC",
            ),
            (
                1_709_251_200,
                "2024-03-01 00:00:00 UTC",
                "01.03.2024 00:00:00 UTC",
            ),
        ] {
            let instant = Timestamp::from_seconds(seconds);
            assert_eq!(super::format_time(instant, &english), iso);
            assert_eq!(super::format_time(instant, &german), localised);
        }
    }
}
