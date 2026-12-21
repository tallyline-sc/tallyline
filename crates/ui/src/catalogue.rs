// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embedded interface languages, protected English notices and typed Fluent messages.

mod card;
mod connection;
mod folder;
mod invalid_setting;
mod message;
mod pack;
mod panel;
mod template;
mod template_issue;
mod template_syntax;
#[cfg(test)]
mod tests;

use crate::api::model::ImportSummary;
use crate::number_text;
use fluent_bundle::FluentArgs;
pub use invalid_setting::InvalidSetting;
pub(crate) use message::Message;
use pack::Pack;
pub use pack::{language_template, template_areas};
use std::io;
use std::sync::Arc;
use tallyline_reporting::api::model::ReportId;
use tallyline_shared_kernel::api::model::{CommodityId, RowId, Timestamp};
use tallyline_submission::api::model::JobId;
use tallyline_workflows::api::model::UiLanguage;
pub use template::TemplateArea;
pub use template_issue::TemplateIssue;

struct Packs {
    english: Pack,
    german: Option<Pack>,
}

fn packs() -> io::Result<Arc<Packs>> {
    let english = Pack::load("en-GB", pack::ENGLISH)?;
    for &id in Message::ALL {
        if !id.dynamic() && english.label(id).is_none() {
            return Err(io::Error::other(format!(
                "Missing source message {}",
                id.id()
            )));
        }
    }
    let german = Pack::load("de-DE", pack::GERMAN).ok();
    Ok(Arc::new(Packs { english, german }))
}

/// A lightweight view of the bundled Fluent resources for the current interface language.
#[derive(Clone)]
pub struct Catalogue {
    packs: Arc<Packs>,
    system: UiLanguage,
    language: UiLanguage,
}

impl Catalogue {
    /// Selects British English as the base language.
    ///
    /// # Errors
    /// Returns an error when the protected source catalogue is invalid.
    pub fn english() -> io::Result<Self> {
        Self::for_system(UiLanguage::English)
    }

    /// Selects German with British English fallback.
    ///
    /// # Errors
    /// Returns an error when the protected source catalogue is invalid.
    pub fn german() -> io::Result<Self> {
        Self::for_system(UiLanguage::German)
    }

    /// Loads the bundled messages for the platform preference.
    ///
    /// # Errors
    /// Returns an error when the protected source catalogue is invalid.
    pub fn for_system(system: UiLanguage) -> io::Result<Self> {
        Ok(Self {
            packs: packs()?,
            system,
            language: system,
        })
    }

    /// Selects a saved preference without changing the underlying platform preference.
    #[must_use]
    pub fn for_language(&self, choice: UiLanguage) -> Self {
        let language = if choice == UiLanguage::System {
            self.system
        } else {
            choice
        };
        Self {
            language,
            system: self.system,
            packs: Arc::clone(&self.packs),
        }
    }

    pub(crate) fn is_german(&self) -> bool {
        self.language == UiLanguage::German && self.packs.german.is_some()
    }

    fn translated(&self) -> Option<&Pack> {
        self.packs.german.as_ref().filter(|_| self.is_german())
    }

    /// Looks up a static label by catalogue key without exposing unknown keys.
    #[must_use]
    pub fn text(&self, key: &str) -> &str {
        let id = key.replace('.', "-");
        Message::ALL
            .iter()
            .find(|msg| msg.id() == id && !msg.dynamic())
            .map_or_else(|| self.label(Message::AppName), |&msg| self.label(msg))
    }

    pub(crate) fn label(&self, id: Message) -> &str {
        self.translated()
            .filter(|_| !id.protected())
            .and_then(|pack| pack.label(id))
            .or_else(|| self.packs.english.label(id))
            .unwrap_or("Tallyline")
    }

    fn format(&self, id: Message, args: &FluentArgs<'_>) -> String {
        self.translated()
            .and_then(|pack| pack.format(id, args))
            .or_else(|| self.packs.english.format(id, args))
            .unwrap_or_else(|| self.label(Message::AppName).to_owned())
    }

    pub(crate) fn at_time(&self, id: Message, time: Timestamp) -> String {
        let mut args = FluentArgs::new();
        args.set(
            "time",
            crate::attachment_views::format_precise_time(time, self),
        );
        self.format(id, &args)
    }

    pub(crate) fn elapsed(&self, count: u128, unit: &'static str) -> String {
        let mut args = FluentArgs::new();
        args.set("unit", unit);
        if let Ok(number) = u32::try_from(count) {
            args.set("count", number);
        } else {
            args.set("count", count.to_string());
        }
        self.format(Message::ReviewElapsed, &args)
    }

    pub(crate) fn report_number(&self, message: Message, report: ReportId) -> String {
        let mut args = FluentArgs::new();
        args.set("report", report.0.to_string());
        self.format(message, &args)
    }

    pub(crate) fn draft_label(&self, message: Message, report: ReportId, context: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("report", report.0.to_string());
        args.set("context", context);
        self.format(message, &args)
    }

    pub(crate) fn manual_commodity(&self, message: Message, commodity: CommodityId) -> String {
        let mut args = FluentArgs::new();
        args.set("commodity", commodity.0.to_string());
        self.format(message, &args)
    }

    pub(crate) fn selected_sizes(
        &self,
        commodity: CommodityId,
        sizes: &str,
        source: &str,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set("commodity", commodity.0.to_string());
        args.set("sizes", sizes);
        args.set("source", source);
        self.format(Message::HomeOcrSelectedSizes, &args)
    }

    pub(crate) fn manual_sizes(
        &self,
        commodity: CommodityId,
        source: Message,
        sizes: &str,
        age: &str,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set("commodity", commodity.0.to_string());
        args.set("source", self.label(source));
        args.set("sizes", sizes);
        args.set("age", age);
        self.format(Message::ManualSizesReference, &args)
    }

    pub(crate) fn blocked_row(&self, row: RowId, commodity: CommodityId, reason: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("row", row.0.to_string());
        args.set("commodity", commodity.0.to_string());
        args.set("reason", reason);
        self.format(Message::ReleaseBlockedRow, &args)
    }

    pub(crate) fn tone_announcement(&self, source: &str, finding: Message) -> String {
        let mut args = FluentArgs::new();
        args.set("source", source);
        args.set("finding", self.label(finding));
        self.format(Message::QueueToneAnnouncement, &args)
    }

    pub(crate) fn numbered(&self, message: Message, number: impl std::fmt::Display) -> String {
        let mut args = FluentArgs::new();
        args.set("number", number.to_string());
        self.format(message, &args)
    }

    pub(crate) fn gap(&self, message: Message, first: usize, second: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("first", first.to_string());
        args.set("second", second.to_string());
        self.format(message, &args)
    }

    pub(crate) fn group_good(&self, message: Message, name: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("name", name);
        self.format(message, &args)
    }

    pub(crate) fn import_summary(
        &self,
        outcome: Message,
        summary: &ImportSummary,
        affected: u64,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set("outcome", self.label(outcome));
        for (name, value) in [
            ("imported", summary.imported),
            ("skipped", summary.skipped),
            ("older", summary.older),
            ("affected", affected),
        ] {
            args.set(name, number_text::grouped(&value.to_string(), self));
        }
        self.format(Message::QueueCaptureScanSummary, &args)
    }

    pub(crate) fn import_issue(&self, reason: Message, count: u64) -> String {
        let mut args = FluentArgs::new();
        args.set("reason", self.label(reason));
        args.set("count", number_text::grouped(&count.to_string(), self));
        self.format(Message::QueueCaptureCount, &args)
    }

    pub(crate) fn pending_images(&self, count: usize) -> String {
        self.image_count(Message::QueueCapturePending, count)
    }

    pub(crate) fn imported_images(&self, count: usize) -> String {
        self.image_count(Message::HomeImports, count)
    }

    fn image_count(&self, message: Message, count: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("count", count);
        args.set("number", number_text::grouped(&count.to_string(), self));
        self.format(message, &args)
    }

    pub(crate) fn page_position(&self, message: Message, number: usize, total: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("number", number.to_string());
        args.set("total", number_text::grouped(&total.to_string(), self));
        self.format(message, &args)
    }

    pub(crate) fn capture_choice(&self, channel: &str, environment: &str, number: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("channel", channel);
        args.set("environment", environment);
        args.set("number", number.to_string());
        self.format(Message::QueueCaptureChoose, &args)
    }

    pub(crate) fn capture_conflict(&self, folder: &str, observed: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("folder", folder);
        args.set("observed", observed);
        self.format(Message::QueueCaptureConflict, &args)
    }

    pub(crate) fn capture_ready(&self, channel: &str, environment: &str) -> String {
        self.channel_target(Message::QueueCaptureReady, channel, environment)
    }

    pub(crate) fn saved_target(&self, channel: &str, environment: &str) -> String {
        self.channel_target(Message::HomeOcrTarget, channel, environment)
    }

    fn channel_target(&self, message: Message, channel: &str, environment: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("channel", channel);
        args.set("environment", environment);
        self.format(message, &args)
    }

    pub(crate) fn capture_version(
        &self,
        message: Message,
        version: &str,
        alternative: Option<&str>,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set("version", version);
        if let Some(alternative) = alternative {
            args.set("alternative", alternative);
        }
        self.format(message, &args)
    }

    pub(crate) fn queue_job(&self, message: Message, job: JobId) -> String {
        let mut args = FluentArgs::new();
        args.set("job", job.0.to_string());
        self.format(message, &args)
    }

    pub(crate) fn queue_row(&self, message: Message, job: JobId, row: RowId) -> String {
        let mut args = FluentArgs::new();
        args.set("job", job.0.to_string());
        args.set("row", row.0.to_string());
        self.format(message, &args)
    }

    pub(crate) fn queue_overview(&self, time: &str, rows: usize, attempts: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("time", time);
        args.set("rows", rows);
        args.set("attempts", attempts);
        self.format(Message::QueueOverview, &args)
    }
}
