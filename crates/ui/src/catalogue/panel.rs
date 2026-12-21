// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Localised logical byte counts without rounding.

use super::{Catalogue, Message};
use crate::number_text;
use fluent_bundle::FluentArgs;
use tallyline_workflows::api::model::{PanelFootprint, PanelUsage};

impl Catalogue {
    pub(crate) fn panel_summary(&self, usage: &PanelUsage) -> String {
        let mut args = FluentArgs::new();
        args.set(
            "missing",
            number_text::grouped(&usage.missing.to_string(), self),
        );
        args.set(
            "unavailable",
            number_text::grouped(&usage.unavailable.to_string(), self),
        );
        self.format(Message::MenuPanelSummary, &args)
    }

    pub(crate) fn panel_size(&self, key: Message, group: PanelFootprint) -> String {
        let mut args = FluentArgs::new();
        args.set(
            "files",
            number_text::grouped(&group.files.to_string(), self),
        );
        args.set(
            "bytes",
            number_text::grouped(&group.bytes.to_string(), self),
        );
        self.format(key, &args)
    }
}
