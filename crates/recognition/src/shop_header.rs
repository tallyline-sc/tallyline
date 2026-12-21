// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shop header vocabulary and the alignment of the right-hand toggle.

use crate::text_line;
use tallyline_shared_kernel::api::model::TradeSide;

/// Recognised section of the terminal's shop list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// Stock offered for purchase.
    InStock,
    /// Goods unavailable for purchase.
    OutOfStock,
    /// Cargo in the selected inventory.
    SellableCargo,
    /// Goods sought by the terminal.
    InDemand,
    /// Goods outside current demand.
    NoDemand,
}

impl Section {
    pub(crate) fn recognise(text: &str) -> Option<Self> {
        [
            ("IN STOCK", Self::InStock),
            ("OUT OF STOCK", Self::OutOfStock),
            ("SELLABLE CARGO", Self::SellableCargo),
            ("IN DEMAND", Self::InDemand),
            ("NO DEMAND", Self::NoDemand),
        ]
        .into_iter()
        .find_map(|(label, section)| {
            let compact = label.split(' ').count() == 2
                && text
                    .trim_matches(' ')
                    .bytes()
                    .map(|b| b.to_ascii_uppercase())
                    .eq(label.bytes().filter(|&b| b != b' '));
            (text_line::matches_label(text, label) || compact).then_some(section)
        })
    }

    pub(crate) fn at_inset(corners: [[f64; 2]; 4], width: f64) -> bool {
        const HEADING_INSET: f64 = 0.12;
        let [a, _, _, d] = corners;
        a[0].max(d[0]) < width * HEADING_INSET
    }

    pub(crate) fn supports_rows(self) -> bool {
        matches!(self, Self::InStock | Self::OutOfStock | Self::InDemand)
    }

    pub(crate) fn witness(self) -> Option<TradeSide> {
        match self {
            Self::InStock | Self::OutOfStock => Some(TradeSide::Buy),
            Self::SellableCargo | Self::InDemand => Some(TradeSide::Sell),
            Self::NoDemand => None,
        }
    }
}

/// Visible toggle on a shop section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expansion {
    /// A cross or minus marks open content.
    Expanded,
    /// A plus marks closed content.
    Collapsed,
    /// Toggles disagree or a marker could belong to more than one label.
    Conflict,
    /// No reliable toggle was read.
    Unknown,
}

impl Expansion {
    pub(crate) fn split(text: &str) -> (&str, Self) {
        let text = text.trim_matches(' ');
        if let Some(label) = text.strip_suffix('+') {
            (label, Self::Collapsed)
        } else if let Some(label) = text.strip_suffix(['x', 'X', '×', '-', '−']) {
            (label, Self::Expanded)
        } else {
            (text, Self::Unknown)
        }
    }
}

/// A visible section label with its rectified position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionHeader {
    /// Recognised shop label.
    pub section: Section,
    /// Visibility of this section's contents.
    pub expansion: Expansion,
    /// Upper edge in working pixels.
    pub top: f64,
}

impl SectionHeader {
    pub(crate) fn supported(self) -> bool {
        matches!(self.expansion, Expansion::Expanded | Expansion::Unknown)
            && self.section.supports_rows()
    }
}
