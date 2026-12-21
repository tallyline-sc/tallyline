// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Path-free startup counts and results of the last folder import.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::status_line;
use egui::accesskit::Role;
use egui::{Ui, UiBuilder};
use std::collections::BTreeMap;
use tallyline_egui::Theme;
use tallyline_egui::symbols::{self, Symbol};

/// Outcome of one folder scan, including any confirmed progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportState {
    /// All reachable candidates have been considered.
    Complete,
    /// The folder was disabled before work started.
    Disabled,
    /// The user cancelled the scan.
    Cancelled,
    /// The root could not be opened or revalidated.
    RootFailure,
    /// A registration outcome needs reconciliation before another attempt.
    RegisterError,
}

/// A reason why a folder entry could not be imported.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ImportIssue {
    /// A previous decode ended without a confirmed result.
    Interrupted,
    /// File access failed.
    Unreadable,
    /// The opened file or its location was replaced.
    Changed,
    /// A link or reparse point was skipped.
    Link,
    /// The capture time could not be represented.
    Time,
    /// The monotonic clock moved backwards.
    Clock,
    /// The worker exceeded its time budget.
    Timeout,
    /// The file was still changing at the deadline.
    Unstable,
    /// The register declined the admission.
    Declined,
    /// The encoded file exceeds the byte limit.
    FileSize,
    /// The image header exceeds the metadata limit.
    Header,
    /// The declared dimensions exceed the pixel limit.
    Pixels,
    /// The embedded colour profile exceeds its byte limit.
    Profile,
    /// The decode would exceed the memory budget.
    Memory,
    /// The container requires an SDR copy.
    Hdr,
    /// The colour encoding requires an SDR copy.
    Colour,
    /// The image format is unsupported.
    Format,
    /// The decoder could not read the file after retries.
    Decode,
}

/// Bounded counters for a scan without file names, hashes or decoder messages.
#[derive(Debug)]
pub struct ImportSummary {
    /// The terminal scan state.
    pub state: ImportState,
    /// Confirmed new images.
    pub imported: u64,
    /// Previously processed or excluded files.
    pub skipped: u64,
    /// Files outside the capture time filter.
    pub older: u64,
    /// Counts grouped by the reason for refusal.
    pub issues: BTreeMap<ImportIssue, u64>,
}

impl ImportSummary {
    pub(crate) fn show(&self, ui: &mut Ui, catalogue: &Catalogue, theme: Theme) {
        let affected = total(&self.issues);
        let (message, icon, tone) = match self.state {
            ImportState::Complete if affected > 0 => (
                Message::QueueCaptureScanWithIssues,
                symbols::FILE_ALERT,
                "caution-fg",
            ),
            ImportState::Complete => (
                Message::QueueCaptureScanComplete,
                symbols::CHECK,
                "text-secondary",
            ),
            ImportState::Disabled => (
                Message::QueueCaptureScanDisabled,
                symbols::FILE_OFF,
                "text-secondary",
            ),
            ImportState::Cancelled => (
                Message::QueueCaptureScanCancelled,
                symbols::FILE_OFF,
                "caution-fg",
            ),
            ImportState::RootFailure => (
                Message::QueueCaptureScanRootFailure,
                symbols::FILE_ALERT,
                "critical-fg",
            ),
            ImportState::RegisterError => (
                Message::QueueCaptureScanRegisterError,
                symbols::ALERT_CIRCLE,
                "critical-fg",
            ),
        };
        let summary = catalogue.import_summary(message, self, affected);
        ui.scope_builder(group(ui, catalogue, Message::QueueCaptureLastScan), |ui| {
            status_line::announce(ui, &summary, icon, tone, theme);
            details(ui, catalogue, theme, &self.issues);
        });
    }
}

pub(super) fn history(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    issues: &BTreeMap<ImportIssue, u64>,
) {
    let count = total(issues);
    if count == 0 {
        return;
    }
    ui.scope_builder(group(ui, catalogue, Message::QueueCaptureStartup), |ui| {
        let title = catalogue.import_issue(Message::QueueCaptureAtStart, count);
        status_line::announce(ui, &title, symbols::FILE_ALERT, "caution-fg", theme);
        details(ui, catalogue, theme, issues);
    });
}

fn group(ui: &Ui, catalogue: &Catalogue, title: Message) -> UiBuilder {
    UiBuilder::new()
        .scope_id(ui.make_persistent_id(title))
        .accessibility_role(Role::Group)
        .accessibility_label(catalogue.label(title))
}

fn total(issues: &BTreeMap<ImportIssue, u64>) -> u64 {
    issues.values().copied().fold(0, u64::saturating_add)
}

fn details(ui: &mut Ui, catalogue: &Catalogue, theme: Theme, issues: &BTreeMap<ImportIssue, u64>) {
    for (&reason, &count) in issues {
        if count == 0 {
            continue;
        }
        let (message, icon, tone) = reason.presentation();
        status_line::show(
            ui,
            &catalogue.import_issue(message, count),
            icon,
            tone,
            theme,
        );
    }
}

impl ImportIssue {
    pub(crate) fn presentation(self) -> (Message, Symbol, &'static str) {
        let warning = |message, icon| (message, icon, "caution-fg");
        match self {
            Self::Interrupted => warning(Message::QueueCaptureInterrupted, symbols::RESTORE),
            Self::Unreadable => warning(Message::QueueCaptureScanUnreadable, symbols::FILE_ALERT),
            Self::Changed => warning(Message::QueueCaptureScanChanged, symbols::FILE_ALERT),
            Self::Link => warning(Message::QueueCaptureScanLink, symbols::FILE_OFF),
            Self::Time => warning(Message::QueueCaptureScanTime, symbols::CLOCK_QUESTION),
            Self::Clock => warning(Message::QueueCaptureScanClock, symbols::CLOCK_QUESTION),
            Self::Timeout => warning(Message::QueueCaptureScanTimeout, symbols::CLOCK),
            Self::Unstable => warning(Message::QueueCaptureScanUnstable, symbols::FILE_ALERT),
            Self::Declined => warning(Message::QueueCaptureScanDeclined, symbols::FILE_OFF),
            Self::FileSize => warning(Message::QueueCaptureScanFileSize, symbols::FILE_ALERT),
            Self::Header => warning(Message::QueueCaptureScanHeader, symbols::FILE_ALERT),
            Self::Pixels => warning(Message::QueueCaptureScanPixels, symbols::ASPECT_RATIO),
            Self::Profile => warning(Message::QueueCaptureScanProfile, symbols::PALETTE),
            Self::Memory => warning(Message::QueueCaptureScanMemory, symbols::FILE_ALERT),
            Self::Hdr => warning(Message::QueueCaptureScanHdr, symbols::FILE_OFF),
            Self::Colour => warning(Message::QueueCaptureScanColour, symbols::HDR),
            Self::Format => warning(Message::QueueCaptureScanFormat, symbols::FILE_OFF),
            Self::Decode => (
                Message::QueueCaptureScanDecode,
                symbols::PHOTO_X,
                "critical-fg",
            ),
        }
    }
}
