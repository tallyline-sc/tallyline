// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transient detector input and whitelisted geometry for terminal location.

use crate::anchor_search::{AnchorPass, AnchorRefusal, AnchorSettings, AnchorTile};
use tallyline_shared_kernel::api::model::{ImageRaster, ProjectiveMap};

const MAX_TILE_LINES: usize = 1_000;
const MAX_PASS_LINES: usize = 4_096;
const MAX_LINE_BYTES: usize = 4_096;

/// A recognised terminal label, with no free text or field interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorLabel {
    /// Terminal header, for location only.
    Commodities,
    /// Shop title.
    ShopInventory,
    /// Location selector title.
    YourInventories,
    /// Cargo size row caption.
    AvailableCargoSize,
}

impl AnchorLabel {
    const fn inventory(self) -> bool {
        matches!(self, Self::ShopInventory | Self::YourInventories)
    }

    fn recognise(text: &str) -> Option<Self> {
        if !text
            .bytes()
            .all(|byte| byte.is_ascii_alphabetic() || matches!(byte, b' ' | b'(' | b')'))
        {
            return None;
        }
        let matches = |expected: &str| {
            let mut observed = text.split_ascii_whitespace();
            expected.split(' ').all(|word| {
                observed
                    .next()
                    .is_some_and(|s| s.eq_ignore_ascii_case(word))
            }) && observed.next().is_none()
        };
        if matches("COMMODITIES") {
            Some(Self::Commodities)
        } else if matches("SHOP INVENTORY") {
            Some(Self::ShopInventory)
        } else if matches("YOUR INVENTORIES") {
            Some(Self::YourInventories)
        } else if matches("AVAILABLE CARGO SIZE") || matches("AVAILABLE CARGO SIZE (SCU)") {
            Some(Self::AvailableCargoSize)
        } else {
            None
        }
    }
}

/// A label and its clockwise detector corners in the decoded image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextAnchor {
    label: AnchorLabel,
    corners: [[f64; 2]; 4],
    inventory_cap: Option<f64>,
}

impl TextAnchor {
    /// Returns the matched label.
    #[must_use]
    pub const fn label(&self) -> AnchorLabel {
        self.label
    }

    /// Returns the decoded-image corners, starting at the top left.
    #[must_use]
    pub const fn corners(&self) -> [[f64; 2]; 4] {
        self.corners
    }
}

/// Label evidence without a panel, readability or intake decision.
#[derive(Debug, PartialEq)]
pub struct AnchorEvidence {
    anchors: Vec<TextAnchor>,
}

impl AnchorEvidence {
    fn smallest_inventory_cap(&self) -> Option<f64> {
        let mut minimum = None;
        for anchor in &self.anchors {
            if anchor.label.inventory() {
                let cap = anchor.inventory_cap?;
                minimum = Some(minimum.map_or(cap, |previous: f64| previous.min(cap)));
            }
        }
        minimum
    }

    /// Returns observations in tile and detector order.
    #[must_use]
    pub fn anchors(&self) -> &[TextAnchor] {
        &self.anchors
    }
}

/// A complete locate pass could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorReadError {
    /// Window planning or rendering failed.
    Window(AnchorRefusal),
    /// The local reader could not process a window.
    Detector,
    /// A tile, pass or individual line exceeded its observation budget.
    Limit,
    /// A detected label has invalid geometry.
    Geometry,
}

/// A transient sink for one window on the local OCR worker.
pub struct AnchorLines<'a> {
    tile: &'a AnchorTile,
    evidence: &'a mut AnchorEvidence,
    remaining: &'a mut usize,
    tile_remaining: usize,
    refusal: Option<AnchorReadError>,
}

impl AnchorLines<'_> {
    /// Accepts a transient tile-local line and any independently measured inventory cap height.
    /// The detector's expanded box height is not a measurement of the glyphs.
    ///
    /// # Errors
    /// Refuses invalid label geometry or excessive input and invalidates the entire pass.
    pub fn observe(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        measured_cap: Option<f64>,
    ) -> Result<(), AnchorReadError> {
        if let Some(reason) = self.refusal {
            return Err(reason);
        }
        let result = self.record(text, corners, measured_cap);
        self.refusal = result.err();
        result
    }

    fn record(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        measured_cap: Option<f64>,
    ) -> Result<(), AnchorReadError> {
        if self.tile_remaining == 0 || *self.remaining == 0 || text.len() > MAX_LINE_BYTES {
            return Err(AnchorReadError::Limit);
        }
        self.tile_remaining -= 1;
        *self.remaining -= 1;
        let Some(label) = AnchorLabel::recognise(text) else {
            return Ok(());
        };
        let mapped = decoded_corners(self.tile, corners)?;
        let inventory_cap = if label.inventory() {
            let [a, b, c, d] = corners;
            let left_height = (d[0] - a[0]).hypot(d[1] - a[1]);
            let right_height = (c[0] - b[0]).hypot(c[1] - b[1]);
            let extent = left_height.max(right_height);
            if measured_cap
                .is_some_and(|height| !height.is_finite() || height <= 0.0 || height > extent)
            {
                return Err(AnchorReadError::Geometry);
            }
            measured_cap
        } else {
            None
        };
        self.evidence.anchors.push(TextAnchor {
            label,
            corners: mapped,
            inventory_cap,
        });
        Ok(())
    }
}

fn decoded_corners(
    tile: &AnchorTile,
    mut corners: [[f64; 2]; 4],
) -> Result<[[f64; 2]; 4], AnchorReadError> {
    let [a, b, c, d] = corners;
    if a[0] >= b[0] || d[0] >= c[0] || a[1] >= d[1] || b[1] >= c[1] {
        return Err(AnchorReadError::Geometry);
    }
    ProjectiveMap::new(corners, tile.dimensions(), [1, 1])
        .map_err(|_| AnchorReadError::Geometry)?;
    for point in &mut corners {
        *point = tile.source_point(*point).ok_or(AnchorReadError::Geometry)?;
    }
    Ok(corners)
}

/// Reads complete local search windows without retaining image pixels or text.
pub trait TextDetector {
    /// Emits all detected lines in window coordinates.
    ///
    /// # Errors
    /// Propagates a rejected observation or local detector failure.
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError>;
}

/// Reads the full frame for terminal labels, keeping only recognised geometry.
///
/// # Errors
/// Discards incomplete results on a window, detector or geometry failure.
pub fn find_text_anchors(
    source: &ImageRaster,
    settings: AnchorSettings,
    detector: &mut dyn TextDetector,
) -> Result<AnchorEvidence, AnchorReadError> {
    let pass = AnchorPass::coarse([source.width(), source.height()], settings)
        .map_err(AnchorReadError::Window)?;
    let reduced = read_pass(source, &pass, detector)?;
    let Some(native) = pass
        .native_retry(reduced.smallest_inventory_cap())
        .map_err(AnchorReadError::Window)?
    else {
        return Ok(reduced);
    };
    read_pass(source, &native, detector)
}

fn read_pass(
    source: &ImageRaster,
    pass: &AnchorPass,
    detector: &mut dyn TextDetector,
) -> Result<AnchorEvidence, AnchorReadError> {
    let mut evidence = AnchorEvidence {
        anchors: Vec::new(),
    };
    let mut remaining = MAX_PASS_LINES;
    for tile in pass.tiles() {
        let raster = tile.raster(source).map_err(AnchorReadError::Window)?;
        let mut lines = AnchorLines {
            tile,
            evidence: &mut evidence,
            remaining: &mut remaining,
            tile_remaining: MAX_TILE_LINES,
            refusal: None,
        };
        detector.read_tile(&raster, &mut lines)?;
        if let Some(reason) = lines.refusal {
            return Err(reason);
        }
    }
    Ok(evidence)
}
