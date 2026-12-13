// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One-line-at-a-time location evidence from the local Small reader.

use crate::runtime::SmallOcrReader;
use tallyline_recognition::api::TextDetector;
use tallyline_recognition::api::model::{AnchorLines, AnchorReadError};
use tallyline_shared_kernel::api::model::ImageRaster;

impl TextDetector for SmallOcrReader<'_> {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        let regions = self.detect(tile).map_err(|_| AnchorReadError::Detector)?;
        for region in regions {
            let read = self
                .read_region(tile, region)
                .map_err(|_| AnchorReadError::Detector)?;
            lines.observe_rectified(
                &read.line.reading.text,
                read.line.region.corners,
                &read.crop,
            )?;
        }
        Ok(())
    }
}
