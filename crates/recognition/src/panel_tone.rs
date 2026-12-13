// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed-size panel luma statistics before any contrast stretch.

const CODE_COUNT: usize = u8::MAX as usize + 1;
const BLACK_PER_MILLE: u32 = 10;
const WHITE_PER_MILLE: u32 = 995;
const PER_MILLE: u32 = 1_000;

/// Measured code values for one upright panel, independent of tone classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelTone {
    samples: u32,
    black: u8,
    white: u8,
}

impl PanelTone {
    pub(crate) fn normalise(
        self,
        pixels: &[u32],
    ) -> Option<impl ExactSizeIterator<Item = u8> + '_> {
        Some(pixels.iter().copied().map(self.stretch()?))
    }

    pub(crate) fn stretch(self) -> Option<impl Fn(u32) -> u8> {
        let span = self.white.checked_sub(self.black)?;
        if span == 0 {
            return None;
        }
        let range = u32::from(span);
        Some(move |pixel| {
            let code = luma(pixel).clamp(self.black, self.white) - self.black;
            ((u32::from(code) * u32::from(u8::MAX) + range / 2) / range) as u8
        })
    }

    /// Returns the number of unmasked working pixels contributing to the measurement.
    #[must_use]
    pub const fn samples(self) -> u32 {
        self.samples
    }

    /// Returns the nearest-rank first percentile in eight-bit luma codes.
    #[must_use]
    pub const fn black(self) -> u8 {
        self.black
    }

    /// Returns the nearest-rank 99.5th percentile in eight-bit luma codes.
    #[must_use]
    pub const fn white(self) -> u8 {
        self.white
    }
}

pub(crate) struct Histogram {
    counts: [u32; CODE_COUNT],
    samples: u32,
}

impl Histogram {
    pub(crate) const fn new() -> Self {
        Self {
            counts: [0; CODE_COUNT],
            samples: 0,
        }
    }

    pub(crate) fn observe(&mut self, argb: u32) {
        self.observe_code(luma(argb));
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "The histogram has one bin for every u8 luma code."
    )]
    pub(crate) fn observe_code(&mut self, code: u8) {
        self.counts[usize::from(code)] += 1;
        self.samples += 1;
    }

    pub(crate) fn measured(&self) -> Option<PanelTone> {
        if self.samples == 0 {
            return None;
        }
        Some(PanelTone {
            samples: self.samples,
            black: self.percentile(BLACK_PER_MILLE)?,
            white: self.percentile(WHITE_PER_MILLE)?,
        })
    }

    pub(crate) fn percentile(&self, per_mille: u32) -> Option<u8> {
        let rank = (u64::from(self.samples) * u64::from(per_mille)).div_ceil(u64::from(PER_MILLE));
        let mut cumulative = 0;
        for (code, count) in (0..=u8::MAX).zip(&self.counts) {
            cumulative += u64::from(*count);
            if cumulative >= rank {
                return Some(code);
            }
        }
        None
    }
}

pub(crate) fn luma(argb: u32) -> u8 {
    const RED: u32 = 2_126;
    const GREEN: u32 = 7_152;
    const BLUE: u32 = 722;
    const WEIGHT: u32 = RED + GREEN + BLUE;
    let [_, red, green, blue] = argb.to_be_bytes().map(u32::from);
    ((RED * red + GREEN * green + BLUE * blue + WEIGHT / 2) / WEIGHT) as u8
}
