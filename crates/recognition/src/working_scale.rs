// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Working panel dimensions derived from the final inventory headings.

use crate::anchor_evidence::TextAnchor;
use crate::anchor_label::AnchorLabel;
use crate::panel_geometry::{PanelLimits, PanelRefusal, PreparedPanels};
use crate::profile_preview::EstimatedPanels;
use crate::shop_frame::TerminalSearch;
use crate::shop_profile::FrameProfile;
use tallyline_shared_kernel::api::model::ProjectiveMap;

const TARGET_CAP_PX: f64 = 22.;

/// Layout-specific ratios of price and location ink heights to their respective headings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextRatios {
    price: f64,
    location: f64,
}

impl TextRatios {
    /// Accepts positive finite ratios to SHOP INVENTORY and YOUR INVENTORIES respectively.
    #[must_use]
    pub fn new(price: f64, location: f64) -> Option<Self> {
        [price, location]
            .into_iter()
            .all(|ratio| ratio.is_finite() && ratio > 0.)
            .then_some(Self { price, location })
    }
}

/// A sizing estimate from two measured headings, before the independent field assessments.
pub struct WorkingScale<'search> {
    search: &'search TerminalSearch<'search>,
    shop: PanelScale,
    location: PanelScale,
}

struct PanelScale {
    cap: f64,
    size: [f64; 2],
}

impl PanelScale {
    fn from_heading(
        search: &TerminalSearch<'_>,
        frame: FrameProfile,
        corners: [[f64; 2]; 4],
        ratio: f64,
    ) -> Option<Self> {
        let mut titles = search
            .evidence()
            .anchors()
            .iter()
            .filter(|title| title.label() == frame.label);
        let first = titles.next()?;
        if titles.any(|title| title != first) {
            return None;
        }
        let cap = first.source_cap_px()? * ratio;
        if !cap.is_finite() || cap <= 0. {
            return None;
        }
        let map = ProjectiveMap::new(corners, search.raster_size(), [1, 1]).ok()?;
        let height = vertical_scale(&map, first)? * TARGET_CAP_PX / cap;
        let aspect = if frame.label == AnchorLabel::ShopInventory && search.shop().is_none() {
            frame.aspect_from_title()
        } else {
            frame.aspect()
        };
        Some(Self {
            cap,
            size: [height * aspect, height],
        })
    }

    fn dimensions(&self, limits: PanelLimits) -> Result<[u32; 2], PanelRefusal> {
        let rounded = self.size.map(f64::round);
        if !rounded
            .into_iter()
            .all(|side| (1.0..=f64::from(limits.max_side())).contains(&side))
        {
            return Err(PanelRefusal::OutputLimit);
        }
        Ok(rounded.map(|side| side as u32))
    }
}

/// Source pixels per unit panel height at the heading centre, including local perspective.
fn vertical_scale(map: &ProjectiveMap, title: &TextAnchor) -> Option<f64> {
    let centre = title
        .corners()
        .into_iter()
        .fold([0., 0.], |[x, y], [u, v]| [x + u / 4., y + v / 4.]);
    let [x, y] = map.from_source(centre)?;
    let [horizontal, vertical, [g, h, k]] = map.output_to_source_matrix();
    let denominator = g.mul_add(x, h.mul_add(y, k));
    let derivative = |[_, b, _]: [f64; 3], value: f64| (b - h * value) / denominator;
    let height = derivative(horizontal, centre[0]).hypot(derivative(vertical, centre[1]));
    (denominator > 0. && height.is_finite() && height > 0.).then_some(height)
}

impl TerminalSearch<'_> {
    /// Estimates both working scales from measured ink and the layout used for this search.
    /// Missing frames, ambiguous headings or absent cap measurements leave the scale unknown.
    #[must_use]
    pub fn working_scale(&self, ratios: TextRatios) -> Option<WorkingScale<'_>> {
        let [shop_corners, location_corners] = self.preview_corners()?;
        let frame = self.profile().shop.0;
        let shop = PanelScale::from_heading(self, frame, shop_corners, ratios.price)?;
        let location = PanelScale::from_heading(
            self,
            self.profile().location.0,
            location_corners,
            ratios.location,
        )?;
        Some(WorkingScale {
            search: self,
            shop,
            location,
        })
    }
}

impl WorkingScale<'_> {
    /// Estimated price digit height in decoded pixels before complete-card measurements.
    #[must_use]
    pub const fn estimated_price_px(&self) -> f64 {
        self.shop.cap
    }

    /// Estimated location letter height in decoded pixels before selector measurements.
    #[must_use]
    pub const fn estimated_location_px(&self) -> f64 {
        self.location.cap
    }

    /// Prepares both masked layout rasters at the target cap height for full-size review.
    ///
    /// # Errors
    /// Refuses unrepresentable dimensions, invalid masking geometry or exceeded preparation limits.
    pub fn prepare_preview(
        &self,
        limits: PanelLimits,
    ) -> Result<PreparedPanels<Option<EstimatedPanels>>, PanelRefusal> {
        self.search.prepare_preview(
            self.shop.dimensions(limits)?,
            self.location.dimensions(limits)?,
            limits,
        )
    }
}
