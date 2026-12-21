// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Capture time and game version evidence for queued and saved captures.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::{attachment_controls, attachment_views, reference_views, status_line};
use egui::Ui;
use egui::accesskit::Live;
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSource, EnvironmentSource, FolderAssignment, FrozenAssignment,
};
use tallyline_egui::{Theme, TypeStyle, symbols};
use tallyline_game::api::model::{CaptureInstant, VersionAtCapture};
use tallyline_workflows::api::model::{OcrPage, OcrVersion};

pub(super) fn show(
    ui: &mut Ui,
    time: CaptureTime,
    entry: &FolderAssignment<'_>,
    catalogue: &Catalogue,
    theme: Theme,
) {
    show_time(ui, time, catalogue, theme);
    if let FolderAssignment::Ready(ready) = entry {
        show_channel_source(ui, ready.source(), catalogue);
        show_version(ui, ready.version(), catalogue, theme);
    }
}

pub(crate) fn saved_source(ui: &mut Ui, page: &OcrPage, catalogue: &Catalogue, theme: Theme) {
    let FrozenAssignment::Bound {
        channel,
        environment,
        source,
    } = page.image.assignment()
    else {
        attachment_controls::status(ui, catalogue, Message::HomeOcrError);
        return;
    };
    ui.strong(catalogue.saved_target(
        reference_views::channel_name(channel, catalogue),
        reference_views::environment_name(environment, catalogue),
    ));
    show_time(ui, page.image.origin().time, catalogue, theme);
    show_channel_source(ui, source, catalogue);
    if page.version == OcrVersion::Unknown {
        ui.label(catalogue.label(Message::HomeOcrVersionMissing));
    } else {
        saved_version(ui, &page.version, catalogue, theme);
    }
    crate::capture_recovery::blocked(ui, catalogue, Message::QueueCaptureOwned);
}

pub(crate) fn saved_version(ui: &mut Ui, saved: &OcrVersion, catalogue: &Catalogue, theme: Theme) {
    match saved.at_save() {
        Ok(version) => show_version(ui, version, catalogue, theme),
        Err(_) => {
            attachment_controls::status(ui, catalogue, Message::HomeOcrError);
        }
    }
}

fn show_time(ui: &mut Ui, time: CaptureTime, catalogue: &Catalogue, theme: Theme) {
    let source = match time.source() {
        CaptureTimeSource::FileName => Message::QueueCaptureFileName,
        CaptureTimeSource::FileMtime => Message::QueueCaptureModified,
        CaptureTimeSource::ClipboardEvent => Message::QueueCaptureClipboard,
        CaptureTimeSource::PasteTime => Message::QueueCapturePaste,
        CaptureTimeSource::User => Message::QueueCaptureUserTime,
    };
    ui.label(TypeStyle::BODY.text(catalogue.label(source)));
    ui.label(TypeStyle::BODY.text(attachment_views::format_precise_time(
        time.timestamp(),
        catalogue,
    )));
    if matches!(time.instant(), CaptureInstant::Uncertain(_)) {
        status_line::show(
            ui,
            catalogue.label(Message::QueueCaptureCheckTime),
            symbols::CLOCK_QUESTION,
            "caution-fg",
            theme,
        );
    }
}

fn show_channel_source(ui: &mut Ui, source: EnvironmentSource, catalogue: &Catalogue) {
    let source = match source {
        EnvironmentSource::Path => Message::QueueCaptureSourcePath,
        EnvironmentSource::Fixed => Message::QueueCaptureSourceFixed,
        EnvironmentSource::User => Message::QueueCaptureSourceUser,
    };
    ui.label(TypeStyle::BODY.text(catalogue.label(source)));
}

fn show_version(ui: &mut Ui, evidence: VersionAtCapture<'_>, catalogue: &Catalogue, theme: Theme) {
    let (text, icon, tone) = match evidence {
        VersionAtCapture::Certain(version) => (
            catalogue.capture_version(Message::QueueCaptureCertain, version.as_str(), None),
            symbols::TAG_CHECK,
            "text-secondary",
        ),
        VersionAtCapture::Provisional(version) => (
            catalogue.capture_version(Message::QueueCaptureProvisional, version.as_str(), None),
            symbols::TAG,
            "info-fg",
        ),
        VersionAtCapture::Uncertain {
            version,
            alternative,
        } => {
            let message = if alternative.is_some() {
                Message::QueueCapturePatch
            } else {
                Message::QueueCaptureUncertain
            };
            (
                catalogue.capture_version(
                    message,
                    version.as_str(),
                    alternative.map(|other| other.as_str()),
                ),
                symbols::TAG_QUESTION,
                "caution-fg",
            )
        }
        VersionAtCapture::Unknown => (
            catalogue.label(Message::QueueCaptureNoVersion).to_owned(),
            symbols::TAG_OFF,
            "critical-fg",
        ),
    };
    let response = status_line::show(ui, &text, icon, tone, theme);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
}
