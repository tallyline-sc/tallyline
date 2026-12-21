// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commodity identities and labels from a single game language.

use std::collections::BTreeMap;
use tallyline_shared_kernel::api::model::CommodityId;

/// A commodity with a documented game spelling and UEX identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LocalisedCommodity {
    /// Hydrogen Fuel, distinct from Hydrogen.
    HydrogenFuel,
    /// Quantum Fuel.
    QuantumFuel,
    /// Recycled Material Composite.
    RecycledMaterialComposite,
    /// Unprocessed Revenant Tree Pollen.
    RevenantTreePollen,
    /// Waste.
    Waste,
}

impl LocalisedCommodity {
    /// Returns the identifier shared by game file observations.
    #[must_use]
    pub const fn id(self) -> CommodityId {
        self.identity().0
    }

    /// Returns the corresponding identity in the English catalogue.
    #[must_use]
    pub const fn identity(self) -> (CommodityId, &'static str) {
        match self {
            Self::HydrogenFuel => (CommodityId(104), "Hydrogen Fuel"),
            Self::QuantumFuel => (CommodityId(87), "Quantum Fuel"),
            Self::RecycledMaterialComposite => (CommodityId(63), "Recycled Material Composite"),
            Self::RevenantTreePollen => (CommodityId(66), "Revenant Tree Pollen"),
            Self::Waste => (CommodityId(79), "Waste"),
        }
    }
}

/// A language source refusal without paths or file contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalisationError {
    /// The selected file is unavailable or invalid UTF-8.
    File,
    /// The file or a selected label exceeds the read budget.
    Limit,
    /// A known label is empty, malformed or repeated.
    InvalidLabel,
    /// No supported commodity label was present.
    NoLabels,
}

/// The recognised commodity spellings in one game language.
#[derive(PartialEq, Eq)]
pub struct GameCommodityNames(BTreeMap<LocalisedCommodity, String>);

impl GameCommodityNames {
    /// Collects unique labels from the selected language.
    ///
    /// # Errors
    /// Requires at least one valid label and rejects duplicate or malformed entries.
    pub fn new<'a>(
        spellings: impl Iterator<Item = (LocalisedCommodity, &'a str)>,
    ) -> Result<Self, LocalisationError> {
        const MAX_LABEL_BYTES: usize = 4096;
        let mut names = BTreeMap::new();
        for (commodity, value) in spellings {
            if value.len() > MAX_LABEL_BYTES {
                return Err(LocalisationError::Limit);
            }
            if !value.chars().any(char::is_alphabetic)
                || value.chars().any(unsupported)
                || names.insert(commodity, value.trim().to_owned()).is_some()
            {
                return Err(LocalisationError::InvalidLabel);
            }
        }
        if names.is_empty() {
            return Err(LocalisationError::NoLabels);
        }
        Ok(Self(names))
    }

    /// Returns recognised labels in stable commodity order.
    pub fn spellings(&self) -> impl Iterator<Item = (LocalisedCommodity, &str)> {
        self.0.iter().map(|(&item, name)| (item, name.as_str()))
    }
}

fn unsupported(glyph: char) -> bool {
    glyph.is_control()
        || matches!(glyph, '<' | '>' | '\u{feff}' | '\u{061c}' | '\u{200e}' | '\u{200f}'
        | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
