// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Axis-aligned area sampling on the shared pixel-edge grid of an anchor pass.

use tallyline_shared_kernel::api::model::ImageRaster;

pub(crate) fn render(
    source: &ImageRaster,
    frame: [u32; 2],
    [left, top]: [u32; 2],
    [width, height]: [u32; 2],
) -> Option<ImageRaster> {
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(width as usize * height as usize)
        .ok()?;
    if frame == [source.width(), source.height()] {
        for y in top..top + height {
            let start = (y * source.width() + left) as usize;
            pixels.extend_from_slice(source.argb().get(start..start + width as usize)?);
        }
    } else {
        for y in top..top + height {
            for x in left..left + width {
                pixels.push(sample(source, frame, x, y)?);
            }
        }
    }
    ImageRaster::new(width, height, pixels).ok()
}

fn sample(source: &ImageRaster, [columns, rows]: [u32; 2], x: u32, y: u32) -> Option<u32> {
    let mut sums = [0_u64; 4];
    let horizontal = overlaps(x, source.width(), columns);
    for (row, wy) in overlaps(y, source.height(), rows) {
        for (column, wx) in horizontal.clone() {
            let pixel = source.argb().get(row * source.width() as usize + column)?;
            for (sum, byte) in sums.iter_mut().zip(pixel.to_be_bytes()) {
                *sum += u64::from(byte) * wx * wy;
            }
        }
    }
    let area = u64::from(source.width()) * u64::from(source.height());
    Some(u32::from_be_bytes(
        sums.map(|sum| ((sum + area / 2) / area) as u8),
    ))
}

/// Counts source cells visited along one axis, including repeated fractional support.
pub(crate) fn visits(indices: std::ops::Range<u32>, source: u32, target: u32) -> u64 {
    if source == target {
        return u64::from(indices.end - indices.start);
    }
    indices
        .map(|index| {
            let span = footprint(index, source, target);
            span.end - span.start
        })
        .sum()
}

fn footprint(index: u32, source: u32, target: u32) -> std::ops::Range<u64> {
    let unit = u64::from(target);
    let begin = u64::from(index) * u64::from(source);
    begin / unit..(begin + u64::from(source)).div_ceil(unit)
}

/// Measures intersections in units of one target-axis subdivision of a source pixel.
fn overlaps(index: u32, source: u32, target: u32) -> impl Iterator<Item = (usize, u64)> + Clone {
    let unit = u64::from(target);
    let begin = u64::from(index) * u64::from(source);
    let end = begin + u64::from(source);
    footprint(index, source, target).map(move |cell| {
        let weight = end.min((cell + 1) * unit) - begin.max(cell * unit);
        (cell as usize, weight)
    })
}
