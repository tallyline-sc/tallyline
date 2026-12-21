// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Privacy-safe recovery messages for rejected persisted settings.

use super::{Catalogue, Message};
use crate::number_text;
use fluent_bundle::FluentArgs;
use tallyline_reporting::api::model::StockSettings;
use tallyline_shared_kernel::api::model::ObservationAgeSettings;
use tallyline_workflows::api::model::{PanelReserve, UiScale, VersionStampMaxAge};

/// A rejected preference with a display-safe field name and optional numeric evidence.
#[derive(Debug, PartialEq, Eq)]
pub struct InvalidSetting {
    name: Message,
    fallback: Fallback,
    rejected: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Fallback {
    Label(Message),
    Scale,
    Reserve,
    VersionAge,
    StockPercent,
    StockMinimum,
    ObservationAge,
}

impl InvalidSetting {
    /// Retains only bounded decimals from known numeric fields, discarding the original key.
    #[must_use]
    pub fn new(key: &str, rejected: Option<&str>) -> Self {
        use Fallback::Label;
        use Message as M;
        let (name, fallback) = match key {
            "settings.language" => (M::SettingsLanguage, Label(M::SettingsLanguageSystem)),
            "settings.theme" => (M::SettingsTheme, Label(M::SettingsSystem)),
            "settings.panel_reserve_mib" => (M::SettingsPanelReserve, Fallback::Reserve),
            "settings.version_stamp_max_age_minutes" => {
                (M::SettingsVersionTitle, Fallback::VersionAge)
            }
            "settings.ui_scale_percent" => (M::SettingsUiScalePercent, Fallback::Scale),
            "settings.stock_percent" => (M::SettingsStockPercent, Fallback::StockPercent),
            "settings.stock_minimum" => (M::SettingsStockMinimum, Fallback::StockMinimum),
            "settings.log_witness" => (M::WitnessTitle, Label(M::WitnessOff)),
            "settings.environment_mapping" => (M::ReferenceMapping, Label(M::SettingsFallback)),
            "settings.game_channel" => (M::ReferenceChannel, Label(M::SettingsFallback)),
            "settings.submission_mode" => (M::SettingsSubmission, Label(M::SettingsModeDry)),
            "settings.observation_age_ms" => {
                (M::SettingsObservationAgeLimit, Fallback::ObservationAge)
            }
            "settings.update_checks"
            | "settings.last_update_attempt"
            | "settings.update_notice" => (M::UpdateTitle, Label(M::SettingsFallback)),
            _ => (M::SettingsTitle, Label(M::SettingsFallback)),
        };
        let rejected = rejected.and_then(|raw| fallback.decimal(raw));
        Self {
            name,
            fallback,
            rejected,
        }
    }
}

impl Fallback {
    fn decimal(&self, raw: &str) -> Option<String> {
        const MAX_DECIMAL_BYTES: usize = 20;
        let value = match self {
            Self::Label(_) => return None,
            // The exact SCU threshold is persisted as a JSON string.
            Self::StockMinimum if raw.starts_with('"') => {
                raw.strip_prefix('"')?.strip_suffix('"')?
            }
            Self::StockMinimum
            | Self::StockPercent
            | Self::Scale
            | Self::Reserve
            | Self::VersionAge
            | Self::ObservationAge => raw,
        };
        if value.len() > MAX_DECIMAL_BYTES {
            return None;
        }
        let unsigned = value.strip_prefix('-').unwrap_or(value);
        let digits =
            |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        let valid = match unsigned.split_once('.') {
            Some((whole, fraction)) => digits(whole) && digits(fraction),
            None => digits(unsigned),
        };
        valid.then(|| value.to_owned())
    }

    fn formatted(&self, value: &str, catalogue: &Catalogue) -> String {
        match self {
            Self::Label(label) => catalogue.label(*label).to_owned(),
            Self::Reserve => format!("{}\u{a0}MiB", number_text::grouped(value, catalogue)),
            Self::VersionAge => format!("{}\u{a0}min", number_text::grouped(value, catalogue)),
            Self::Scale | Self::StockPercent => number_text::percentage(value, catalogue),
            Self::StockMinimum => format!("{}\u{a0}SCU", number_text::grouped(value, catalogue)),
            Self::ObservationAge => format!("{}\u{a0}ms", number_text::grouped(value, catalogue)),
        }
    }

    fn value(&self, catalogue: &Catalogue) -> String {
        let numeric = match self {
            Self::Label(label) => return catalogue.label(*label).to_owned(),
            Self::Reserve => PanelReserve::default().mib().to_string(),
            Self::VersionAge => VersionStampMaxAge::default().minutes().to_string(),
            Self::Scale => UiScale::default().percent().to_string(),
            Self::StockPercent => StockSettings::baseline()
                .tolerance()
                .percent()
                .get()
                .to_string(),
            Self::StockMinimum => StockSettings::baseline().tolerance().minimum().to_string(),
            Self::ObservationAge => ObservationAgeSettings::baseline()
                .maximum()
                .as_millis()
                .to_string(),
        };
        self.formatted(&numeric, catalogue)
    }
}

impl Catalogue {
    /// Explains the rejected field and the active default in the current language.
    #[must_use]
    pub fn invalid_setting(&self, issue: &InvalidSetting) -> String {
        let mut args = FluentArgs::new();
        args.set("setting", self.label(issue.name));
        args.set("default", issue.fallback.value(self));
        let id = if let Some(value) = &issue.rejected {
            args.set("rejected", issue.fallback.formatted(value, self));
            Message::SettingsInvalidNumber
        } else {
            Message::SettingsInvalidValue
        };
        self.format(id, &args)
    }
}
