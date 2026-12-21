// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Editable source-pixel outlines for local inspection.

use crate::anchor_labels::{AnchorReadError, TextDetector};
use crate::anchor_search::AnchorSettings;
use crate::manual_panels;
use crate::profile_match::{self, ProfileMiss};
use crate::profile_preview::{EstimatedPanels, ProfilePreview};
use crate::shop_profile::{LocationProfile, ShopProfile, TerminalProfile};
use tallyline_shared_kernel::api::model::ImageRaster;

type Corners = [[u32; 2]; 4];

/// Unconfirmed clockwise source edges, starting at the upper left and excluding header input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PanelProposal {
    /// A complete search without a unique pair of outlines.
    Missing(ProfileMiss),
    /// Both outlines follow measured frame edges.
    Measured {
        /// The shop outline.
        shop: Corners,
        /// The first inventory selector.
        location: Corners,
    },
    /// At least one outline depends on the layout estimate.
    Estimated {
        /// The shop outline.
        shop: Corners,
        /// The first inventory selector.
        location: Corners,
        /// The outlines inferred from their titles.
        estimated: EstimatedPanels,
    },
}

impl TerminalProfile {
    /// Returns the uncalibrated Pyro Gateway layout for manual review only.
    #[must_use]
    pub fn pyro_gateway_preview() -> Option<Self> {
        const TOLERANCE: f64 = 0.1;
        Some(Self {
            shop: ShopProfile::new([14., 10.], 140., [452., 778.], TOLERANCE)?,
            location: LocationProfile::new([0., 25.], 162., [404., 44.], TOLERANCE)?,
        })
    }
}

/// Proposes editable outlines without inferring the private header or approving a crop.
///
/// # Errors
/// Refuses incomplete searches and pairs that cannot be represented in whole source pixels.
pub fn locate_for_review(
    image: &ImageRaster,
    detector: &mut dyn TextDetector,
) -> Result<PanelProposal, AnchorReadError> {
    let profile = TerminalProfile::pyro_gateway_preview().ok_or(AnchorReadError::Geometry)?;
    let selection = profile_match::match_terminal_profiles(
        image,
        AnchorSettings::default(),
        detector,
        &[profile],
    )?;
    if let Some(reason) = selection.miss() {
        return Ok(PanelProposal::Missing(reason));
    }
    let search = selection.for_review().ok_or(AnchorReadError::Geometry)?;
    let pair = search.preview_corners().ok_or(AnchorReadError::Geometry)?;
    let [shop, location] = pair.map(|outline| outline.map(|point| point.map(f64::round)));
    if !manual_panels::valid_pair(shop, location, search.raster_size()) {
        return Err(AnchorReadError::Geometry);
    }
    let [shop, location] =
        [shop, location].map(|outline| outline.map(|point| point.map(|edge| edge as u32)));
    Ok(
        match search.profile_preview().map(ProfilePreview::estimated) {
            Some(estimated) => PanelProposal::Estimated {
                shop,
                location,
                estimated,
            },
            None => PanelProposal::Measured { shop, location },
        },
    )
}
