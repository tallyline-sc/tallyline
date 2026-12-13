// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transient detector input and whitelisted geometry for terminal location.

use crate::anchor_label::AnchorLabel;
use crate::anchor_search::{AnchorPass, AnchorRefusal, AnchorSettings, AnchorTile};
use crate::cargo_row::{self, CargoRow};
use crate::inventory_ink;
use crate::terminal_structure::{self, PriceOverlap};
use tallyline_shared_kernel::api::model::{ImageRaster, ProjectiveMap};

const MAX_TILE_LINES: usize = 1_000;
const MAX_PASS_LINES: usize = 4_096;
const MAX_LINE_BYTES: usize = 4_096;
const MAX_INVENTORY_PIXELS: usize = 1_048_576;

enum CapEvidence<'a> {
    Measured(Option<f64>),
    Rectified(&'a ImageRaster),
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
    anchors: Vec<TextAnchor>,
    separate_prices: bool,
    cargo_row: bool,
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

/// A complete locate pass could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorReadError {
    /// Window planning or rendering failed.
    Window(AnchorRefusal),
    /// The local reader could not process a window.
    Detector,
    /// A window, pass, line, cargo probe or group of overlapping prices exceeded its budget.
    Limit,
    /// A label or structural clue has invalid geometry.
    Geometry,
}

/// A transient sink for one window on the local OCR worker.
pub struct AnchorLines<'a> {
    tile: &'a AnchorTile,
    anchors: &'a mut Vec<TextAnchor>,
    prices: &'a mut PriceOverlap,
    source: &'a ImageRaster,
    contrast: &'a mut Option<u8>,
    cargo: &'a mut CargoRow,
    remaining: &'a mut usize,
    remaining_ink: Option<&'a mut usize>,
    tile_remaining: usize,
    refusal: Option<AnchorReadError>,
}

impl AnchorLines<'_> {
    /// Accepts a transient tile-local line and any independently measured inventory cap height.
    /// The detector's expanded box height is not a measurement of the glyphs.
    ///
    /// # Errors
    /// Refuses invalid observation geometry or excessive input and invalidates the entire pass.
    pub fn observe(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        measured_cap: Option<f64>,
    ) -> Result<(), AnchorReadError> {
        self.accept(text, corners, CapEvidence::Measured(measured_cap))
    }

    /// Measures inventory ink in an unscaled rectified line before discarding the crop.
    /// Ambiguous ink leaves the height unknown for the native retry decision.
    ///
    /// # Errors
    /// Invalid geometry or excessive input invalidates the entire pass.
    pub fn observe_rectified(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        crop: &ImageRaster,
    ) -> Result<(), AnchorReadError> {
        self.accept(text, corners, CapEvidence::Rectified(crop))
    }

    fn accept(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        evidence: CapEvidence<'_>,
    ) -> Result<(), AnchorReadError> {
        if let Some(reason) = self.refusal {
            return Err(reason);
        }
        let result = self.record(text, corners, evidence);
        self.refusal = result.err();
        result
    }

    fn record(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        evidence: CapEvidence<'_>,
    ) -> Result<(), AnchorReadError> {
        if self.tile_remaining == 0 || *self.remaining == 0 || text.len() > MAX_LINE_BYTES {
            return Err(AnchorReadError::Limit);
        }
        self.tile_remaining -= 1;
        *self.remaining -= 1;
        let Some(label) = AnchorLabel::recognise(text) else {
            if terminal_structure::literal_price(text) {
                self.prices
                    .observe(decoded_corners(self.tile, corners)?)
                    .map_err(|_| AnchorReadError::Limit)?;
            } else if let Some(size) = cargo_row::literal_size(text) {
                self.cargo
                    .observe(
                        self.source,
                        self.contrast,
                        size,
                        decoded_corners(self.tile, corners)?,
                    )
                    .map_err(|_| AnchorReadError::Limit)?;
            }
            return Ok(());
        };
        let mapped = decoded_corners(self.tile, corners)?;
        let inventory_cap = if label.inventory() {
            let measured = match evidence {
                CapEvidence::Measured(height) => height,
                CapEvidence::Rectified(crop) => self.measure_inventory(text, corners, crop)?,
            };
            checked_cap(corners, measured)?
        } else {
            None
        };
        self.anchors.push(TextAnchor {
            label,
            corners: mapped,
            inventory_cap,
        });
        Ok(())
    }

    fn measure_inventory(
        &mut self,
        text: &str,
        corners: [[f64; 2]; 4],
        crop: &ImageRaster,
    ) -> Result<Option<f64>, AnchorReadError> {
        let Some(remaining) = self.remaining_ink.as_deref_mut() else {
            return Ok(None);
        };
        *remaining = remaining
            .checked_sub(crop.argb().len())
            .ok_or(AnchorReadError::Limit)?;
        let letters = text.bytes().filter(u8::is_ascii_alphabetic).count();
        Ok(inventory_ink::measure(
            crop,
            corners,
            self.tile.dimensions(),
            letters,
        ))
    }
}

fn checked_cap(
    [a, b, c, d]: [[f64; 2]; 4],
    measured: Option<f64>,
) -> Result<Option<f64>, AnchorReadError> {
    let left = (d[0] - a[0]).hypot(d[1] - a[1]);
    let right = (c[0] - b[0]).hypot(c[1] - b[1]);
    if measured
        .is_some_and(|height| !height.is_finite() || height <= 0.0 || height > left.max(right))
    {
        return Err(AnchorReadError::Geometry);
    }
    Ok(measured)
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

/// Reads the full frame for label geometry and structural clues, discarding the text.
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
    let mut contrast = None;
    let reduced = read_pass(source, &mut contrast, &pass, detector)?;
    let Some(native) = pass
        .native_retry(reduced.smallest_inventory_cap())
        .map_err(AnchorReadError::Window)?
    else {
        return Ok(reduced);
    };
    read_pass(source, &mut contrast, &native, detector)
}

fn read_pass(
    source: &ImageRaster,
    contrast: &mut Option<u8>,
    pass: &AnchorPass,
    detector: &mut dyn TextDetector,
) -> Result<AnchorEvidence, AnchorReadError> {
    let mut anchors = Vec::new();
    let mut prices = PriceOverlap::default();
    let mut cargo = CargoRow::new();
    let mut remaining = MAX_PASS_LINES;
    let mut remaining_ink =
        (pass.dimensions() != [source.width(), source.height()]).then_some(MAX_INVENTORY_PIXELS);
    for tile in pass.tiles() {
        let raster = tile.raster(source).map_err(AnchorReadError::Window)?;
        let mut lines = AnchorLines {
            tile,
            anchors: &mut anchors,
            prices: &mut prices,
            source,
            contrast,
            cargo: &mut cargo,
            remaining: &mut remaining,
            remaining_ink: remaining_ink.as_mut(),
            tile_remaining: MAX_TILE_LINES,
            refusal: None,
        };
        detector.read_tile(&raster, &mut lines)?;
        if let Some(reason) = lines.refusal {
            return Err(reason);
        }
    }
    Ok(AnchorEvidence {
        anchors,
        separate_prices: prices.separated(),
        cargo_row: cargo.found(pass.minimum_cargo_boxes()),
    })
}
