// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embedded interface languages, protected English notices and typed Fluent messages.

mod connection;
mod invalid_setting;
mod message;
mod pack;
mod template;
mod template_issue;
mod template_syntax;
#[cfg(test)]
mod tests;

use fluent_bundle::FluentArgs;
pub use invalid_setting::InvalidSetting;
pub(crate) use message::Message;
use pack::Pack;
pub use pack::{language_template, template_areas};
use std::io;
use std::sync::Arc;
use tallyline_shared_kernel::api::model::{CommodityId, RowId};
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

    pub(crate) fn manual_commodity(&self, message: Message, commodity: CommodityId) -> String {
        let mut args = FluentArgs::new();
        args.set("commodity", commodity.0.to_string());
        self.format(message, &args)
    }

    pub(crate) fn blocked_row(&self, row: RowId, commodity: CommodityId, reason: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("row", row.0.to_string());
        args.set("commodity", commodity.0.to_string());
        args.set("reason", reason);
        self.format(Message::ReleaseBlockedRow, &args)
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
