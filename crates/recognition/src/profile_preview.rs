// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Candidate geometry for a mandatory privacy preview when edge evidence is incomplete.

use crate::anchor_evidence::TextAnchor;
use crate::anchor_label::AnchorLabel;
use crate::panel_geometry::{
    GeometryProvenance, PanelGeometry, PanelLimits, PanelRefusal, PreparedPanels, SuppliedPanels,
};
use crate::panel_preparation;
use crate::shop_profile::{Estimate, FrameProfile};
use tallyline_shared_kernel::api::model::{ImageRaster, ProjectiveMap};

type Corners = [[f64; 2]; 4];

/// Frames inferred from profiles in a proposed pair of crops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstimatedPanels {
    /// Only the shop extent uses a profile.
    Shop,
    /// Only the location field uses a profile.
    Location,
    /// Neither frame has a measured outline.
    Both,
}

/// A candidate pair that still needs header masking and full-size privacy confirmation.
pub struct ProfilePreview<'image> {
    source: &'image ImageRaster,
    shop: Corners,
    location: Corners,
    estimated: EstimatedPanels,
}

impl<'image> ProfilePreview<'image> {
    pub(crate) fn new(
        source: &'image ImageRaster,
        shop: Corners,
        location: Corners,
        estimated: EstimatedPanels,
    ) -> Option<Self> {
        if !location
            .iter()
            .all(|field| shop.iter().all(|edge| field[0] < edge[0]))
        {
            return None;
        }
        Some(Self {
            source,
            shop,
            location,
            estimated,
        })
    }

    /// Returns the measured shop or the title-bounded estimate, clockwise from the upper left.
    #[must_use]
    pub const fn shop(&self) -> Corners {
        self.shop
    }

    /// Returns the first selector's clockwise corners, starting at its upper left.
    #[must_use]
    pub const fn location(&self) -> Corners {
        self.location
    }

    /// Identifies the estimates without replacing measured evidence.
    #[must_use]
    pub const fn estimated(&self) -> EstimatedPanels {
        self.estimated
    }

    /// Masks the supplied header before sampling both outputs from the original capture.
    /// The resulting pair requires full-size privacy confirmation.
    ///
    /// # Errors
    /// Refuses invalid geometry, obscured panels and work or allocation limits.
    pub fn prepare(
        &self,
        header: Corners,
        shop_size: [u32; 2],
        location_size: [u32; 2],
        limits: PanelLimits,
    ) -> Result<PreparedPanels, PanelRefusal> {
        let panels = SuppliedPanels {
            shop: PanelGeometry {
                corners: self.shop,
                output: shop_size,
            },
            location: PanelGeometry {
                corners: self.location,
                output: location_size,
            },
            header,
            provenance: GeometryProvenance::Profile,
        };
        panel_preparation::prepare_panels(self.source, &panels, limits)
    }
}

pub(crate) fn project(
    title: TextAnchor,
    profile: FrameProfile,
    raster: [u32; 2],
) -> Option<Corners> {
    let Estimate {
        left,
        top,
        width,
        height,
        slope,
        ..
    } = profile.estimate(title)?;
    let right = left + width;
    let delta = slope * width;
    let bottom = top + height;
    let mut corners = [
        [left, top],
        [right, top + delta],
        [right, bottom + delta],
        [left, bottom],
    ];
    if !profile.plausible(title, corners, raster) {
        return None;
    }
    if title.label() == AnchorLabel::ShopInventory {
        let [[x, y], ..] = title.corners();
        let start = y + slope * (left - x);
        corners[0][1] = start;
        corners[1][1] = start + delta;
        ProjectiveMap::new(corners, raster, [1, 1]).ok()?;
        if !profile.matches_shape(corners) {
            return None;
        }
    }
    Some(corners)
}
