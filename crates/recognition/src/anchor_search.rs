// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded full-frame search for terminal labels in decoded raster coordinates.

use crate::anchor_raster;
use crate::cargo_row;
use tallyline_shared_kernel::api::model::ImageRaster;

const DETECTOR_STRIDE: u32 = 32;
const DECODED_PIXEL_LIMIT: u64 = 20_000_000;
const PASS_TILE_LIMIT: u32 = 64;
const PASS_SAMPLE_LIMIT: u64 = 128_000_000;
const MIN_DETECTOR_SIDE: u32 = 736;
const OVERLAP_TENTHS: u32 = 3;

/// Release settings for the reduced search and overlapping detector windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnchorSettings {
    coarse_height: u32,
    tile_side: u32,
    retry_cap: u32,
    minimum_cargo_boxes: u8,
}

impl AnchorSettings {
    /// Selects the coarse height, detector side and inventory cap threshold in pixels.
    ///
    /// # Errors
    /// Requires a height and cap in 1..=1080 and a multiple of 32 in 736..=2048 for the side.
    pub fn new(coarse_height: u32, tile_side: u32, retry_cap: u32) -> Result<Self, AnchorRefusal> {
        let limits = Self::default();
        if !(1..=limits.coarse_height).contains(&coarse_height)
            || !(MIN_DETECTOR_SIDE..=limits.tile_side).contains(&tile_side)
            || !tile_side.is_multiple_of(DETECTOR_STRIDE)
            || !(1..=limits.coarse_height).contains(&retry_cap)
        {
            return Err(AnchorRefusal::Settings);
        }
        Ok(Self {
            coarse_height,
            tile_side,
            retry_cap,
            ..limits
        })
    }

    /// Sets the minimum number of aligned sizes needed for the cargo row clue.
    ///
    /// # Errors
    /// Requires at least two sizes and at most the seven distinct cargo sizes.
    pub fn with_minimum_cargo_boxes(mut self, minimum: u8) -> Result<Self, AnchorRefusal> {
        if !(cargo_row::MIN_ROW..=cargo_row::MAX_ROW).contains(&minimum) {
            return Err(AnchorRefusal::Settings);
        }
        self.minimum_cargo_boxes = minimum;
        Ok(self)
    }
}

impl Default for AnchorSettings {
    fn default() -> Self {
        Self {
            coarse_height: 1080,
            tile_side: 2048,
            retry_cap: 8,
            minimum_cargo_boxes: cargo_row::MIN_ROW,
        }
    }
}

/// A search cannot cover the full raster within its fixed limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorRefusal {
    /// The requested search settings exceed the supported profile.
    Settings,
    /// The complete tile could not be allocated or sampled.
    Raster,
    /// The decoded dimensions are empty or above the intake budget.
    Dimensions,
    /// Required overlap, tile count or source visits would exceed the search budget.
    TileLimit,
    /// The inventory cap height is outside the search frame or non-finite.
    CapHeight,
}

/// A transient search window, including its mapping back to the decoded image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnchorTile {
    source: [u32; 2],
    frame: [u32; 2],
    origin: [u32; 2],
    dimensions: [u32; 2],
}

impl AnchorTile {
    pub(crate) fn source_scale(self) -> [f64; 2] {
        let [sw, sh] = self.source.map(f64::from);
        let [fw, fh] = self.frame.map(f64::from);
        [sw / fw, sh / fh]
    }

    /// Returns the top-left pixel edge in the search frame.
    #[must_use]
    pub const fn origin(&self) -> [u32; 2] {
        self.origin
    }

    /// Returns the window extent before detector preprocessing.
    #[must_use]
    pub const fn dimensions(&self) -> [u32; 2] {
        self.dimensions
    }

    /// Produces one transient locate window, potentially including the private terminal header.
    ///
    /// # Errors
    /// Refuses a different source size or failure to produce a complete raster.
    pub fn raster(&self, source: &ImageRaster) -> Result<ImageRaster, AnchorRefusal> {
        if self.source != [source.width(), source.height()] {
            return Err(AnchorRefusal::Dimensions);
        }
        anchor_raster::render(source, self.frame, self.origin, self.dimensions)
            .ok_or(AnchorRefusal::Raster)
    }

    /// Maps a finite tile-local pixel edge, including the far boundary, to the decoded image.
    #[must_use]
    pub fn source_point(&self, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
        let [width, height] = self.dimensions.map(f64::from);
        if !(0.0..=width).contains(&x) || !(0.0..=height).contains(&y) {
            return None;
        }
        let [left, top] = self.origin.map(f64::from);
        let [sw, sh] = self.source.map(f64::from);
        let [fw, fh] = self.frame.map(f64::from);
        Some([(left + x) * sw / fw, (top + y) * sh / fh])
    }
}

/// A complete row-major schedule with no image data.
#[derive(Debug, PartialEq, Eq)]
pub struct AnchorPass {
    settings: AnchorSettings,
    source: [u32; 2],
    frame: [u32; 2],
    tiles: Vec<AnchorTile>,
}

pub(crate) fn check_dimensions([width, height]: [u32; 2]) -> Result<(), AnchorRefusal> {
    let pixels = u64::from(width) * u64::from(height);
    if !(1..=DECODED_PIXEL_LIMIT).contains(&pixels) {
        return Err(AnchorRefusal::Dimensions);
    }
    Ok(())
}

impl AnchorPass {
    /// Plans a full-width search at or below the native decoded resolution.
    ///
    /// # Errors
    /// Refuses invalid decoded dimensions or a schedule exceeding the tile budget.
    pub fn coarse(
        [width, height]: [u32; 2],
        settings: AnchorSettings,
    ) -> Result<Self, AnchorRefusal> {
        check_dimensions([width, height])?;
        let rows = height.min(settings.coarse_height);
        let scaled =
            (u64::from(width) * u64::from(rows) + u64::from(height / 2)) / u64::from(height);
        let columns = u32::try_from(scaled.max(1)).map_err(|_| AnchorRefusal::Dimensions)?;
        Self::plan([width, height], [columns, rows], settings)
    }

    fn plan(
        source: [u32; 2],
        frame: [u32; 2],
        settings: AnchorSettings,
    ) -> Result<Self, AnchorRefusal> {
        let [width, height] = frame;
        let overlap = (height * OVERLAP_TENTHS).div_ceil(10);
        let shorter = width.min(height).min(MIN_DETECTOR_SIDE);
        let side = settings.tile_side * shorter / MIN_DETECTOR_SIDE;
        let across = Axis::new(width, side, overlap)?;
        let down = Axis::new(height, side, overlap)?;
        let count = across.count.saturating_mul(down.count);
        let [sw, sh] = source;
        if count > PASS_TILE_LIMIT
            || across.visits(sw, width) * down.visits(sh, height) > PASS_SAMPLE_LIMIT
        {
            return Err(AnchorRefusal::TileLimit);
        }
        let dimensions = [across.span, down.span];
        let tiles = down
            .origins()
            .flat_map(|y| {
                across.origins().map(move |x| AnchorTile {
                    source,
                    frame,
                    origin: [x, y],
                    dimensions,
                })
            })
            .collect();
        Ok(Self {
            settings,
            source,
            frame,
            tiles,
        })
    }

    /// Plans a native pass for missing inventory labels or a small minimum cap in frame pixels.
    ///
    /// An already native search never needs another pass.
    ///
    /// # Errors
    /// Refuses invalid measurements or a native schedule above the tile budget.
    pub fn native_retry(&self, smallest_cap: Option<f64>) -> Result<Option<Self>, AnchorRefusal> {
        let [_, rows] = self.frame;
        if let Some(cap) = smallest_cap {
            if !cap.is_finite() || cap <= 0.0 || cap > f64::from(rows) {
                return Err(AnchorRefusal::CapHeight);
            }
            if cap >= f64::from(self.settings.retry_cap) {
                return Ok(None);
            }
        }
        if self.source == self.frame {
            return Ok(None);
        }
        Self::plan(self.source, self.source, self.settings).map(Some)
    }

    /// Returns the dimensions used to map the search frame back to the source.
    #[must_use]
    pub const fn dimensions(&self) -> [u32; 2] {
        self.frame
    }

    pub(crate) const fn minimum_cargo_boxes(&self) -> u8 {
        self.settings.minimum_cargo_boxes
    }

    /// Returns all windows, including those outside the centre monitor.
    #[must_use]
    pub fn tiles(&self) -> &[AnchorTile] {
        &self.tiles
    }
}

struct Axis {
    span: u32,
    travel: u32,
    count: u32,
}

impl Axis {
    fn new(length: u32, side: u32, overlap: u32) -> Result<Self, AnchorRefusal> {
        let span = length.min(side);
        let travel = length - span;
        let count = if travel == 0 {
            1
        } else if span > overlap {
            1 + travel.div_ceil(span - overlap)
        } else {
            return Err(AnchorRefusal::TileLimit);
        };
        Ok(Self {
            span,
            travel,
            count,
        })
    }

    /// Summing each axis independently counts repeated samples across the Cartesian tile grid.
    fn visits(&self, source: u32, target: u32) -> u64 {
        self.origins()
            .map(|origin| anchor_raster::visits(origin..origin + self.span, source, target))
            .sum()
    }

    /// Distributes excess overlap across seams without a short final window.
    fn origins(&self) -> impl Iterator<Item = u32> {
        (0..self.count).map(|index| index * self.travel / (self.count - 1).max(1))
    }
}
