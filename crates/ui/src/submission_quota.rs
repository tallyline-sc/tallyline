// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Honest token-quota reset checks without promised dispatch times.

use crate::api::Catalogue;
use crate::catalogue::Message;
use tallyline_shared_kernel::api::model::Timestamp;
pub(crate) fn show(ui: &mut egui::Ui, reset: Option<Timestamp>, catalogue: &Catalogue) {
    match reset {
        Some(reset) => {
            ui.label(format!(
                "{} {}",
                catalogue.label(Message::QueueQuotaResetCheck),
                crate::attachment_views::format_time(reset, catalogue)
            ));
        }
        None => {
            ui.label(catalogue.label(Message::QueueQuotaResetUnavailable));
        }
    }
    ui.label(catalogue.label(Message::QueueQuotaFullGate));
}
