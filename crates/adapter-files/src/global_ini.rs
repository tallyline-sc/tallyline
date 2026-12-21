// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded access to a selected game language file.

use crate::file_metadata::TextError;
use crate::{export_directory, file_metadata};
use std::path::Path;
use tallyline_game::api::GameLocalizationSource;
use tallyline_game::api::model::{GameCommodityNames, LocalisationError, LocalisedCommodity};

const MAX_INI_BYTES: u64 = 16 * 1024 * 1024;

/// A selected `global.ini` in a stable local directory.
pub struct GlobalIni<'a>(&'a Path);

impl<'a> GlobalIni<'a> {
    /// Selects an absolute path without opening the file.
    #[must_use]
    pub const fn new(path: &'a Path) -> Self {
        Self(path)
    }
}

impl GameLocalizationSource for GlobalIni<'_> {
    fn read(&self) -> Result<GameCommodityNames, LocalisationError> {
        if self.0.file_name().is_none_or(|name| name != "global.ini") {
            return Err(LocalisationError::File);
        }
        let parent = self.0.parent().ok_or(LocalisationError::File)?;
        let directory = export_directory::checked(parent).map_err(|_| LocalisationError::File)?;
        let text = file_metadata::read_text(&directory.join("global.ini"), MAX_INI_BYTES).map_err(
            |error| match error {
                TextError::Limit => LocalisationError::Limit,
                TextError::File => LocalisationError::File,
            },
        )?;
        let source = text.strip_prefix('\u{feff}').unwrap_or(&text);
        GameCommodityNames::new(source.lines().filter_map(label))
    }
}

fn label(line: &str) -> Option<(LocalisedCommodity, &str)> {
    let (key, value) = line.split_once('=').unwrap_or((line, ""));
    let item = match key.strip_suffix(",P").unwrap_or(key) {
        "items_commodities_type_plasmaFuel" => LocalisedCommodity::HydrogenFuel,
        "items_commodities_type_quantumFuel" => LocalisedCommodity::QuantumFuel,
        "items_commodities_type_RMC" => LocalisedCommodity::RecycledMaterialComposite,
        "items_commodities_altruciatoxin_unprocessed" => LocalisedCommodity::RevenantTreePollen,
        "items_commodities_type_waste" => LocalisedCommodity::Waste,
        _ => return None,
    };
    let value = value.strip_prefix("<EM3>[!]</EM3>").unwrap_or(value);
    Some((item, value))
}
