// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Worker feedback without file paths, rejected values or transport diagnostics.

use crate::api::Catalogue;
use crate::catalogue::{InvalidSetting, Message};
use std::borrow::Cow;

/// A persistent worker notice resolved in the current display language.
#[derive(Debug, PartialEq, Eq)]
pub enum BackgroundFailure {
    /// Rejected settings and the defaults used in their place.
    InvalidSettings(Vec<InvalidSetting>),
    /// A working data directory permits access by other users.
    StoragePermissions,
    /// Local settings or stored data could not be decoded.
    StorageInvalid,
    /// Local storage or its worker failed to initialise or stopped.
    StorageUnavailable,
    /// The last explicit settings change could not be persisted.
    SettingsSave,
    /// The settings worker could not accept a command.
    SettingsUnavailable,
    /// The reference worker could not process a refresh.
    ReferenceUnavailable,
}

impl BackgroundFailure {
    pub(crate) fn text<'a>(&self, catalogue: &'a Catalogue) -> Cow<'a, str> {
        let message = match self {
            Self::InvalidSettings(issues) => {
                let mut text = String::new();
                for issue in issues {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(&catalogue.invalid_setting(issue));
                }
                return Cow::Owned(text);
            }
            Self::StoragePermissions => Message::FeedbackStoragePermissions,
            Self::StorageInvalid => Message::FeedbackStorageInvalid,
            Self::StorageUnavailable => Message::FeedbackStorageUnavailable,
            Self::SettingsSave => Message::FeedbackSettingsSave,
            Self::SettingsUnavailable => Message::SettingsWorkerUnavailable,
            Self::ReferenceUnavailable => Message::ReferenceWorkerUnavailable,
        };
        Cow::Borrowed(catalogue.label(message))
    }
}
