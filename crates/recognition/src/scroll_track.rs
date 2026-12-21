// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relative contrast along the right-hand rail of a rectified shop.

use crate::panel_geometry::PreparedPanel;
use crate::panel_tone::Histogram;
use crate::scroll_thumb::ScrollThumb;

/// Probe columns in the upright shop.
struct ScrollTrack {
    left: [u32; 3],
    centre: [u32; 3],
    right: [u32; 3],
}

// Margins in linearly stretched panel luma codes.
const TRACK_CONTRAST: u8 = 7;
const THUMB_CONTRAST: u8 = 32;
const PER_MILLE: u32 = 1_000;
const SEARCH_TOP: u32 = 115;
const SEARCH_BOTTOM: u32 = 955;
const MIN_TRACK_HEIGHT: usize = 750;
const MIN_EDGE_SUPPORT: usize = 950;
const TAIL_PER_MILLE: u32 = 40;

/// Returns one distinct thumb only when the complete rail is visible.
pub(crate) fn measure(shop: &PreparedPanel) -> Option<ScrollThumb> {
    let stretch = shop.tone()?.stretch()?;
    let raster = shop.raster();
    let track = ScrollTrack::new(raster.width())?;
    let height = raster.height();
    let rows = height * SEARCH_TOP / PER_MILLE..height * SEARCH_BOTTOM / PER_MILLE;
    let start = rows.start;
    let mut profile = Vec::with_capacity(rows.len());
    let mut supported = 0;
    let mut ended = false;
    for y in rows {
        let sample = |x: u32| {
            let index = (y * raster.width() + x) as usize;
            shop.eligible(index).then_some(())?;
            Some(stretch(*raster.argb().get(index)?))
        };
        let centre = median(track.centre, sample)?;
        let right = median(track.right, sample)?;
        if centre.saturating_sub(right) < TRACK_CONTRAST {
            ended |= !profile.is_empty();
            continue;
        }
        if ended || y == start {
            return None;
        }
        let left = median(track.left, sample)?;
        supported += usize::from(centre.saturating_sub(left) >= TRACK_CONTRAST);
        profile.push(centre);
    }
    // Card borders may intersect the inner flank but cannot define the rail.
    if !ended
        || profile.len() * (PER_MILLE as usize) < height as usize * MIN_TRACK_HEIGHT
        || supported * (PER_MILLE as usize) < profile.len() * MIN_EDGE_SUPPORT
    {
        return None;
    }
    locate(&profile)
}

impl ScrollTrack {
    fn new(width: u32) -> Option<Self> {
        let column = |fraction: u32| width * fraction / PER_MILLE;
        let track = Self {
            left: [930, 934, 937].map(column),
            centre: [954, 959, 964].map(column),
            right: [981, 985, 990].map(column),
        };
        for probes in [track.left, track.centre, track.right] {
            if !probes.is_sorted_by(|a, b| a < b) {
                return None;
            }
        }
        Some(track)
    }
}

fn median(columns: [u32; 3], sample: impl Fn(u32) -> Option<u8>) -> Option<u8> {
    let [a, b, c] = columns.map(sample);
    let mut codes = [a?, b?, c?];
    codes.sort_unstable();
    let [_, middle, _] = codes;
    Some(middle)
}

fn locate(profile: &[u8]) -> Option<ScrollThumb> {
    let mut histogram = Histogram::new();
    for &code in profile {
        histogram.observe_code(code);
    }
    let low = histogram.percentile(TAIL_PER_MILLE)?;
    let high = histogram.percentile(PER_MILLE - TAIL_PER_MILLE)?;
    if high.checked_sub(low)? < THUMB_CONTRAST {
        return None;
    }
    let threshold = low.midpoint(high);
    // A rounded rail cap may begin with a blended row below the thumb.
    let profile = match profile {
        [cap, next, ..] if low < *cap && *cap < threshold && *next > threshold => {
            profile.get(1..)?
        }
        _ => profile,
    };
    let start = profile.iter().position(|&value| value > threshold)?;
    let end = profile.iter().rposition(|&value| value > threshold)? + 1;
    if profile
        .get(start..end)?
        .iter()
        .any(|&value| value <= threshold)
    {
        return None;
    }
    ScrollThumb::new(
        u32::try_from(start).ok()?,
        u32::try_from(end).ok()?,
        u32::try_from(profile.len()).ok()?,
    )
}
