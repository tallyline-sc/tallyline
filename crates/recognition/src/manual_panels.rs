// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source-scale manual panel geometry for local inspection.

use crate::panel_geometry::{
    GeometryProvenance, PanelGeometry, PanelLimits, PanelRefusal, PreparedPanels, SourceGeometry,
};
use crate::{panel_preparation, text_line};
use tallyline_shared_kernel::api::model::ImageRaster;

type Corners = [[u32; 2]; 4];

/// Two clockwise outlines and the independent lower edge of the private header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManualPanels {
    shop: Corners,
    location: Corners,
    header_bottom: u32,
}

impl ManualPanels {
    /// Records source-pixel edges starting at the upper left of each outline.
    #[must_use]
    pub const fn new(shop: Corners, location: Corners, header_bottom: u32) -> Self {
        Self {
            shop,
            location,
            header_bottom,
        }
    }

    /// Checks saved outlines and derives their raster sizes without reading the original image.
    ///
    /// # Errors
    /// Refuses invalid outlines, a missing or excessive header, hidden panels and output limits.
    pub fn source_geometry(self, dimensions: [u32; 2]) -> Result<SourceGeometry, PanelRefusal> {
        let [shop, location] = self.checked_panels(dimensions)?;
        let outputs = [shop.output, location.output];
        panel_preparation::validate_output(outputs, PanelLimits::default())?;
        Ok(SourceGeometry::new(
            dimensions,
            self.shop,
            self.location,
            self.header_bottom,
            outputs,
        ))
    }

    fn checked_panels(self, dimensions: [u32; 2]) -> Result<[PanelGeometry; 2], PanelRefusal> {
        let panels = [self.shop, self.location].map(geometry);
        let [shop, location] = panels;
        if !(1..=dimensions[1]).contains(&self.header_bottom)
            || !valid_pair(shop.corners, location.corners, dimensions)
        {
            return Err(PanelRefusal::Geometry);
        }
        let first_visible = f64::from(self.header_bottom) + 1.;
        if panels
            .iter()
            .any(|panel| panel.corners.iter().all(|&[_, y]| y <= first_visible))
        {
            return Err(PanelRefusal::PrivacyExtent);
        }
        Ok(panels)
    }

    /// Masks the full header before sampling either panel at source scale.
    ///
    /// # Errors
    /// Refuses invalid outlines, hidden panels and excessive allocation or sampling.
    pub fn preview(self, image: &ImageRaster) -> Result<PreparedPanels, PanelRefusal> {
        let width = f64::from(image.width());
        let y = f64::from(self.header_bottom);
        let dimensions = [image.width(), image.height()];
        let panels = self.checked_panels(dimensions)?;
        let pair = panel_preparation::prepare_pair(
            image,
            panels,
            [[0., 0.], [width, 0.], [width, y], [0., y]],
            GeometryProvenance::Manual,
            PanelLimits::default(),
        )?;
        if pair.shop().tone().is_none() || pair.location().tone().is_none() {
            return Err(PanelRefusal::PrivacyExtent);
        }
        Ok(pair.at_source_scale(SourceGeometry::new(
            dimensions,
            self.shop,
            self.location,
            self.header_bottom,
            panels.map(|panel| panel.output),
        )))
    }
}

pub(crate) fn valid_pair(
    shop: [[f64; 2]; 4],
    location: [[f64; 2]; 4],
    dimensions: [u32; 2],
) -> bool {
    text_line::valid_corners(shop, dimensions)
        && text_line::valid_corners(location, dimensions)
        && panel_preparation::location_precedes_shop(location, shop)
}

fn geometry(outline: Corners) -> PanelGeometry {
    let corners = outline.map(|point| point.map(f64::from));
    let [a, b, c, d] = corners;
    let length = |[x, y]: [f64; 2], [u, v]: [f64; 2]| (x - u).hypot(y - v).ceil() as u32;
    PanelGeometry {
        corners,
        output: [
            length(a, b).max(length(d, c)),
            length(a, d).max(length(b, c)),
        ],
    }
}
