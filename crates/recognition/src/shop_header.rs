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
        .find_map(|(label, section)| text_line::matches_label(text, label).then_some(section))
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
    /// An x marks open content.
    Expanded,
    /// A plus marks closed content.
    Collapsed,
    /// Inline and independently located toggles disagree.
    Conflict,
    /// No reliable toggle was read.
    Unknown,
}

impl Expansion {
    pub(crate) fn split(text: &str) -> (&str, Self) {
        let text = text.trim_matches(' ');
        if let Some(label) = text.strip_suffix('+') {
            (label, Self::Collapsed)
        } else if let Some(label) = text.strip_suffix(['x', 'X', '×']) {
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

#[derive(Clone, Copy)]
struct Bounds {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    preceding: usize,
}

impl Bounds {
    fn aligned(self, marker: Self) -> bool {
        self.preceding == marker.preceding
            && self.right < marker.left
            && self.top < marker.bottom
            && marker.top < self.bottom
    }
}

#[derive(Default)]
pub(crate) struct HeaderLines {
    labels: Vec<(SectionHeader, Bounds)>,
    markers: Vec<(Expansion, Bounds)>,
}

impl HeaderLines {
    pub(crate) fn observe(&mut self, text: &str, corners: [[f64; 2]; 4], preceding: usize) {
        let [a, b, c, d] = corners;
        let bounds = Bounds {
            left: a[0].min(d[0]),
            right: b[0].max(c[0]),
            top: a[1].min(b[1]),
            bottom: c[1].max(d[1]),
            preceding,
        };
        let (label, expansion) = Expansion::split(text);
        if label.is_empty() && expansion != Expansion::Unknown {
            self.markers.push((expansion, bounds));
        } else if let Some(section) = Section::recognise(label) {
            self.labels.push((
                SectionHeader {
                    section,
                    expansion,
                    top: bounds.top,
                },
                bounds,
            ));
        }
    }

    pub(crate) fn ordered(mut self) -> Vec<LocatedHeader> {
        self.labels.sort_by(|(_, a), (_, b)| {
            a.preceding
                .cmp(&b.preceding)
                .then_with(|| a.top.total_cmp(&b.top))
        });
        for (marker, bounds) in self.markers {
            let mut candidates = self
                .labels
                .iter_mut()
                .filter(|(_, label)| label.aligned(bounds));
            if let Some((header, _)) = candidates.next()
                && candidates.next().is_none()
            {
                header.expansion = match header.expansion {
                    Expansion::Unknown => marker,
                    known if known == marker => known,
                    Expansion::Expanded | Expansion::Collapsed | Expansion::Conflict => {
                        Expansion::Conflict
                    }
                };
            }
        }
        let mut previous: Option<Bounds> = None;
        self.labels
            .into_iter()
            .map(|(header, bounds)| {
                let mut extent = bounds;
                let mut contested = false;
                if let Some(last) = previous
                    && last.preceding == bounds.preceding
                {
                    contested = last.bottom > bounds.top;
                    extent.bottom = last.bottom.max(bounds.bottom);
                }
                previous = Some(extent);
                LocatedHeader {
                    header,
                    bottom: extent.bottom,
                    preceding: bounds.preceding,
                    contested,
                }
            })
            .collect()
    }
}

pub(crate) struct LocatedHeader {
    pub(crate) header: SectionHeader,
    pub(crate) bottom: f64,
    pub(crate) preceding: usize,
    pub(crate) contested: bool,
}
