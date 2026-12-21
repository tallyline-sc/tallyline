// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cargo outlines in the lower band of complete shop cards.

use crate::card_layout::{CaptureLayout, CompleteCard};
use crate::layout_refusal::LayoutRefusal;
use crate::panel_geometry::{PreparedPanel, PreparedPanels};
use crate::panel_tone::{self, Histogram};
use crate::shop_regions::ShopRegion;
use crate::{cargo_outline, cargo_row};
use std::ops::Range;

/// Independent outline evidence for the optional sizes on one complete card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CargoBoxes {
    /// An independent count, including zero if a reader established absence.
    Count(usize),
    /// The band does not support a reliable count.
    Uncertain,
}

impl CaptureLayout {
    /// Counts cargo outlines in screen order with the original candidate indices.
    /// Supply the same prepared shop used to assess the layout.
    ///
    /// # Errors
    /// Refuses a different raster size or an overlap involving a complete card.
    pub fn cargo_boxes(
        &self,
        panels: &PreparedPanels<impl Copy>,
    ) -> Result<Vec<(usize, CargoBoxes)>, LayoutRefusal> {
        Ok(self
            .cargo_runs(panels)?
            .map(|(index, run)| (index, run.count()))
            .collect())
    }

    pub(crate) fn cargo_runs<'a>(
        &'a self,
        panels: &'a PreparedPanels<impl Copy>,
    ) -> Result<impl Iterator<Item = (usize, Run)> + 'a, LayoutRefusal> {
        let shop = panels.shop();
        let image = shop.raster();
        if self.dimensions != [image.width(), image.height()] {
            return Err(LayoutRefusal::Viewport);
        }
        Ok(self.separated_cards()?.iter().map(|card| {
            let band = Band { card, shop };
            (card.index, band.measure().unwrap_or(Run::Uncertain))
        }))
    }
}

pub(crate) enum Run {
    Uniform,
    Uncertain,
    Outlines(Vec<Range<f64>>),
}

impl Run {
    pub(crate) fn count(&self) -> CargoBoxes {
        self.cells().map_or(CargoBoxes::Uncertain, |cells| {
            CargoBoxes::Count(cells.len())
        })
    }

    pub(crate) fn cells(&self) -> Option<&[Range<f64>]> {
        match self {
            Self::Uniform | Self::Uncertain => None,
            Self::Outlines(cells) => Some(cells),
        }
    }
}

pub(crate) fn strip_region(card: &CompleteCard, width: f64) -> ShopRegion {
    let edge = |at: f64| {
        let x = width * at;
        let top = card.top.at(at);
        let height = card.bottom.at(at) - top;
        let [start, _, _, end] = Band::DOWN;
        [
            [x, height.mul_add(start, top)],
            [x, height.mul_add(end, top)],
        ]
    };
    let [a, d] = edge(Band::ACROSS.start);
    let [b, c] = edge(Band::ACROSS.end);
    ShopRegion::from_observation([a, b, c, d])
}

pub(crate) enum Placement {
    Outside,
    Partial,
    Inside,
}

pub(crate) fn placement(card: &CompleteCard, width: f64, corners: [[f64; 2]; 4]) -> Placement {
    let [start, upper, lower, end] = Band::DOWN;
    let points = corners.map(|[x, y]| {
        let at = x / width;
        let top = card.top.at(at);
        let height = card.bottom.at(at) - top;
        (at, (y - top) / height)
    });
    if points.iter().all(|&(x, _)| x <= Band::ACROSS.start)
        || points.iter().all(|&(x, _)| x >= Band::ACROSS.end)
        || points.iter().all(|&(_, y)| y <= start)
        || points.iter().all(|&(_, y)| y >= end)
    {
        return Placement::Outside;
    }
    let middle = f64::midpoint(upper, lower);
    if points
        .iter()
        .all(|&(x, y)| Band::ACROSS.contains(&x) && (start..end).contains(&y))
        && points.iter().take(2).all(|&(_, y)| y <= middle)
        && points.iter().skip(2).all(|&(_, y)| y >= middle)
    {
        Placement::Inside
    } else {
        Placement::Partial
    }
}

pub(crate) const STRIP_START: f64 = 0.68;

enum Background {
    Uniform,
    Median(u8),
}

struct Band<'a> {
    card: &'a CompleteCard,
    shop: &'a PreparedPanel,
}

impl Band<'_> {
    /// Fractions of shop width and card height for the lower cargo strip.
    const ACROSS: Range<f64> = 0.22..0.92;
    /// Outer limits and the middle strip between opposing edges.
    const DOWN: [f64; 4] = [STRIP_START, 0.77, 0.89, 0.96];
    /// Stroke contrast relative to the eligible shop's percentile span.
    const CONTRAST_DIVISOR: u8 = 6;

    fn columns(&self) -> Range<u32> {
        let width = f64::from(self.shop.raster().width());
        (Self::ACROSS.start * width).ceil() as u32..(Self::ACROSS.end * width).floor() as u32
    }

    fn rows(&self, x: u32) -> [u32; 4] {
        let at = (f64::from(x) + 0.5) / f64::from(self.shop.raster().width());
        let top = self.card.top.at(at);
        let height = self.card.bottom.at(at) - top;
        Self::DOWN.map(|fraction| (height.mul_add(fraction, top) - 0.5).ceil() as u32)
    }

    fn sample(&self, x: u32, y: u32) -> Option<u8> {
        let image = self.shop.raster();
        let index = (y * image.width() + x) as usize;
        if !self.shop.eligible(index) {
            return None;
        }
        image.argb().get(index).copied().map(panel_tone::luma)
    }

    fn background(&self, contrast: u8) -> Option<Background> {
        const MEDIAN_PER_MILLE: u32 = 500;
        let mut histogram = Histogram::new();
        let mut darkest = u8::MAX;
        let mut brightest = u8::MIN;
        for x in self.columns() {
            let [start, upper, lower, end] = self.rows(x);
            if start >= upper || upper >= lower || lower >= end {
                return None;
            }
            for y in start..end {
                let code = self.sample(x, y)?;
                darkest = darkest.min(code);
                brightest = brightest.max(code);
                histogram.observe_code(code);
            }
        }
        if darkest == brightest {
            return Some(Background::Uniform);
        }
        let median = histogram.percentile(MEDIAN_PER_MILLE)?;
        let dark = median - darkest >= contrast;
        let bright = brightest - median >= contrast;
        (dark != bright).then_some(Background::Median(median))
    }

    fn measure(&self) -> Option<Run> {
        let tone = self.shop.tone()?;
        let contrast = tone
            .white()
            .checked_sub(tone.black())?
            .div_ceil(Self::CONTRAST_DIVISOR);
        if contrast == 0 {
            return None;
        }
        let Background::Median(background) = self.background(contrast)? else {
            return Some(Run::Uniform);
        };
        let columns = self
            .columns()
            .map(|x| {
                let [start, upper, lower, end] = self.rows(x);
                let ink = |y| {
                    self.sample(x, y)
                        .is_some_and(|code| code.abs_diff(background) >= contrast)
                };
                Column::read(start..end, upper..lower, ink)
            })
            .collect::<Vec<_>>();
        measure_run(
            &columns,
            self.columns().start,
            self.shop.raster().width() as usize,
        )
        .map(Run::Outlines)
    }
}

#[derive(Clone, Copy)]
struct Stroke {
    start: u32,
    end: u32,
}

impl Stroke {
    /// Half-open runs in neighbouring columns can meet diagonally.
    fn touches(self, other: Self) -> bool {
        self.start <= other.end && other.start <= self.end
    }
}

struct Column {
    top: Option<Stroke>,
    bottom: Option<Stroke>,
    side: bool,
    hollow: bool,
}

impl Column {
    fn read(band: Range<u32>, middle: Range<u32>, ink: impl Fn(u32) -> bool) -> Self {
        let first = band.clone().find(|&y| ink(y));
        let last = band.clone().rev().find(|&y| ink(y));
        let crosses =
            first.is_some_and(|a| a < middle.start) && last.is_some_and(|b| b >= middle.end);
        let top = first.map(|start| Stroke {
            start,
            end: (start..band.end).find(|&y| !ink(y)).unwrap_or(band.end),
        });
        let bottom = last.map(|end| Stroke {
            start: (band.start..=end)
                .rev()
                .find(|&y| !ink(y))
                .map_or(band.start, |y| y + 1),
            end: end + 1,
        });
        Self {
            top,
            bottom,
            side: crosses && top.zip(bottom).is_some_and(|(a, b)| a.end == b.end),
            hollow: crosses && !middle.into_iter().any(ink),
        }
    }

    fn clear(&self) -> bool {
        self.top.is_none()
    }
}

fn enclosed(cell: &[Column], width: usize) -> Option<()> {
    const BOX_WIDTH: Range<f64> = 0.055..0.09;
    const FLANK_DIVISOR: usize = 10;
    let flank = cell.len().div_ceil(FLANK_DIVISOR);
    let left = cell.iter().take(flank).position(|column| column.side)?;
    let right = cell.len()
        - 1
        - cell
            .iter()
            .rev()
            .take(flank)
            .position(|column| column.side)?;
    let inner = cell.get(left..=right)?;
    if !BOX_WIDTH.contains(&(inner.len() as f64 / width as f64)) {
        return None;
    }
    let half = inner.len() / 2;
    if !inner.iter().take(half).any(|column| column.hollow)
        || !inner.iter().rev().take(half).any(|column| column.hollow)
    {
        return None;
    }
    for column in inner {
        let span = column.bottom?.end - column.top?.start;
        if !cargo_outline::comparable(f64::from(span), inner.len() as f64) {
            return None;
        }
    }
    for [a, b] in cell.array_windows() {
        if !a.top?.touches(b.top?) || !a.bottom?.touches(b.bottom?) {
            return None;
        }
    }
    Some(())
}

fn measure_run(columns: &[Column], start: u32, width: usize) -> Option<Vec<Range<f64>>> {
    if !columns.first()?.clear() || !columns.last()?.clear() {
        return None;
    }
    let mut left = f64::from(start);
    let mut cells = Vec::new();
    let mut previous_width = None;
    for cell in columns.chunk_by(|a, b| a.clear() == b.clear()) {
        let right = left + cell.len() as f64;
        let span = left..right;
        left = right;
        if cell.first()?.clear() {
            if let Some(span) = previous_width
                && cell.len() * 2 > span
            {
                return None;
            }
            continue;
        }
        enclosed(cell, width)?;
        previous_width = Some(cell.len());
        if cells.len() == usize::from(cargo_row::MAX_ROW) {
            return None;
        }
        cells.push(span);
    }
    (!cells.is_empty()).then_some(cells)
}
