// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One-line-at-a-time anchor and shop evidence from the local Small reader.

use crate::detection::DbError;
use crate::runtime::{SmallOcrReader, SmallTextLine};
use tallyline_recognition::api::model::PriceGeometry;
use tallyline_recognition::api::model::{AnchorLines, AnchorReadError, LayoutRefusal, ShopLines};
use tallyline_recognition::api::{ShopDetector, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

impl SmallTextLine {
    /// Measures the leading mark for a candidate price in the original detector raster.
    /// This does not establish a card or a field assignment.
    ///
    /// # Errors
    /// Refuses a region that cannot be rectified within the detector limits.
    pub fn price_geometry(&self, image: &ImageRaster) -> Result<Option<PriceGeometry>, DbError> {
        let crop = self.region.rectify(image)?;
        Ok(self.reading.first_character_span(&crop).and_then(|first| {
            PriceGeometry::measure(
                &crop,
                self.region.corners,
                [image.width(), image.height()],
                first,
            )
        }))
    }
}

impl SmallOcrReader<'_> {
    fn visit_lines<E: Copy>(
        &mut self,
        image: &ImageRaster,
        failure: E,
        mut observe: impl FnMut(&SmallTextLine, &ImageRaster) -> Result<(), E>,
    ) -> Result<(), E> {
        let regions = self.detect(image).map_err(|_| failure)?;
        for region in regions {
            let read = self.read_region(image, region).map_err(|_| failure)?;
            observe(&read.line, &read.crop)?;
        }
        Ok(())
    }
}

impl TextDetector for SmallOcrReader<'_> {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        self.visit_lines(tile, AnchorReadError::Detector, |line, crop| {
            lines.observe_rectified(&line.reading.text, line.region.corners, crop)
        })
    }
}

impl ShopDetector for SmallOcrReader<'_> {
    fn read_shop(
        &mut self,
        shop: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        self.visit_lines(shop, LayoutRefusal::Detector, |line, crop| {
            lines.observe_rectified(
                &line.reading.text,
                line.region.corners,
                crop,
                line.reading.first_character_span(crop),
            )
        })
    }
}
