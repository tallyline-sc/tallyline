// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Transient evidence of aligned, outlined container sizes in the decoded frame.

use crate::cargo_outline::{self, Outline, ProbeLimit};
use tallyline_shared_kernel::api::model::{ContainerSize, ImageRaster};

pub(crate) const MIN_ROW: u8 = 2;
pub(crate) const MAX_ROW: u8 = 7;

const MAX_PROBES: usize = 1_000_000;

pub(crate) struct CargoRow {
    remaining: usize,
    boxes: Vec<CargoBox>,
}

impl CargoRow {
    pub(crate) const fn new() -> Self {
        Self {
            remaining: MAX_PROBES,
            boxes: Vec::new(),
        }
    }

    pub(crate) fn observe(
        &mut self,
        image: &ImageRaster,
        threshold: &mut Option<u8>,
        size: ContainerSize,
        corners: [[f64; 2]; 4],
    ) -> Result<(), ProbeLimit> {
        let contrast = *threshold.get_or_insert_with(|| cargo_outline::contrast(image));
        let Some(outline) = cargo_outline::measure(image, corners, &mut self.remaining, contrast)?
        else {
            return Ok(());
        };
        self.boxes.push(CargoBox {
            size,
            outline,
            length: 1,
        });
        Ok(())
    }

    /// The size order gives a bounded acyclic search independent of detector emission order.
    pub(crate) fn found(mut self, minimum: u8) -> bool {
        self.boxes.sort_unstable_by_key(|item| item.size);
        let mut rest = self.boxes.as_mut_slice();
        while let Some((current, following)) = rest.split_first_mut() {
            for next in following.iter_mut() {
                if current.size < next.size
                    && current.length >= next.length
                    && current.outline.precedes(&next.outline)
                {
                    next.length = current.length + 1;
                    if next.length >= minimum {
                        return true;
                    }
                }
            }
            rest = following;
        }
        false
    }
}

pub(crate) fn literal_size(text: &str) -> Option<ContainerSize> {
    if !matches!(text.len(), 1 | 2)
        || text.starts_with('0')
        || !text.bytes().all(|value| value.is_ascii_digit())
    {
        return None;
    }
    ContainerSize::from_scu(text.parse().ok()?)
}

struct CargoBox {
    size: ContainerSize,
    outline: Outline,
    length: u8,
}
