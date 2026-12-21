// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Discardable geometry and ink measurements from a complete detector pass.

use crate::anchor_label::AnchorLabel;
use crate::inventory_ink::CapHeight;

/// A label and its clockwise detector corners in the decoded image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextAnchor {
    pub(crate) label: AnchorLabel,
    pub(crate) corners: [[f64; 2]; 4],
    pub(crate) inventory_cap: Option<CapHeight>,
}

impl TextAnchor {
    /// Returns the matched label.
    #[must_use]
    pub const fn label(&self) -> AnchorLabel {
        self.label
    }

    /// Returns the shortest measured inventory letter in decoded pixels when available.
    #[must_use]
    pub fn source_cap_px(&self) -> Option<f64> {
        self.inventory_cap.map(|height| height.source)
    }

    /// Returns the decoded-image corners, starting at the top left.
    #[must_use]
    pub const fn corners(&self) -> [[f64; 2]; 4] {
        self.corners
    }
}

/// Recovery reason after neither frame fitting nor the layout profile found a plausible panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocateMiss {
    /// An English terminal label was present.
    NotLocated,
    /// Terminal structure was present without any recognised English label.
    LayoutLabelsNotRecognised,
    /// The completed search found neither labels nor terminal structure.
    WrongScreen,
}

/// Label and structural evidence without a panel, readability or intake decision.
#[derive(Debug, PartialEq)]
pub struct AnchorEvidence {
    pub(crate) anchors: Vec<TextAnchor>,
    pub(crate) separate_prices: bool,
    pub(crate) cargo_row: bool,
}

impl AnchorEvidence {
    pub(crate) fn smallest_inventory_cap(&self) -> Option<f64> {
        let mut minimum = None;
        for anchor in &self.anchors {
            if anchor.label.inventory() {
                let cap = anchor.inventory_cap?.window;
                minimum = Some(minimum.map_or(cap, |previous: f64| previous.min(cap)));
            }
        }
        minimum
    }

    /// Classifies a failed frame and profile fit for explicit manual recovery.
    /// No outcome admits an automatic clipboard capture.
    #[must_use]
    pub fn after_failed_location(&self) -> LocateMiss {
        if !self.anchors.is_empty() {
            LocateMiss::NotLocated
        } else if self.separate_prices || self.cargo_row {
            LocateMiss::LayoutLabelsNotRecognised
        } else {
            LocateMiss::WrongScreen
        }
    }

    /// Returns whether two separate price-shaped regions survived the final pass.
    #[must_use]
    pub const fn has_separate_prices(&self) -> bool {
        self.separate_prices
    }

    /// Returns whether enough distinct, ascending outlined sizes survived the final pass.
    #[must_use]
    pub const fn has_cargo_row(&self) -> bool {
        self.cargo_row
    }

    /// Returns observations in tile and detector order.
    #[must_use]
    pub fn anchors(&self) -> &[TextAnchor] {
        &self.anchors
    }
}
