// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded desktop commands for the settings worker.

use crate::api::model::SettingsCommand;
use tallyline_workflows::api::ConfirmedDiagnosticExport;

/// One requested operation on the local worker, with no automatic retries.
pub enum LocalCommand {
    /// One anonymous GET to check the active UEX connection.
    TestConnection,
    /// A settings change or refresh.
    Settings(SettingsCommand),
    /// A frozen diagnostic preview acknowledged for one local write.
    SaveDiagnostics {
        /// The user's transient selection of an existing private directory.
        directory: String,
        /// Masked sections as displayed to the user.
        export: ConfirmedDiagnosticExport,
    },
}
