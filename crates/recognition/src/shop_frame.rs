// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Conservative border fitting on the raster used by the final title search.

use crate::anchor_evidence::{AnchorEvidence, TextAnchor};
use crate::anchor_label::AnchorLabel;
use crate::anchor_labels::{self, AnchorReadError, TextDetector};
use crate::anchor_search::AnchorSettings;
use crate::frame_edge::{Axis, Band};
use crate::panel_geometry::{PanelGeometry, PanelLimits, PanelRefusal, PreparedPanels};
use crate::panel_preparation;
use crate::profile_preview::{self, EstimatedPanels, ProfilePreview};
use crate::shop_profile::{Estimate, FrameProfile, ShopProfile, TerminalProfile};
use crate::terminal_header;
use tallyline_shared_kernel::api::model::ImageRaster;

/// Shop frame evidence with the final anchor pass, without a crop or privacy decision.
#[derive(Debug, PartialEq)]
pub struct ShopSearch {
    evidence: AnchorEvidence,
    corners: Option<[[f64; 2]; 4]>,
}

impl ShopSearch {
    /// Returns final label and structure evidence for fallback or recovery.
    #[must_use]
    pub const fn evidence(&self) -> &AnchorEvidence {
        &self.evidence
    }

    /// Returns measured clockwise raster-edge corners starting at the top left.
    #[must_use]
    pub const fn corners(&self) -> Option<[[f64; 2]; 4]> {
        self.corners
    }
}

/// Searches the whole image and fits four edges near an unambiguous shop title.
/// An absent fit leaves the final observations available for the layout fallback.
///
/// # Errors
/// Returns an error if any required search pass was incomplete.
pub fn find_shop_frame(
    source: &ImageRaster,
    settings: AnchorSettings,
    detector: &mut dyn TextDetector,
    profile: ShopProfile,
) -> Result<ShopSearch, AnchorReadError> {
    let evidence = anchor_labels::find_text_anchors(source, settings, detector)?;
    let corners = measure(source, &evidence, profile.0);
    Ok(ShopSearch { evidence, corners })
}

/// Independently measured panels from one complete inventory search.
pub struct TerminalSearch<'image> {
    source: &'image ImageRaster,
    shop: ShopSearch,
    location: Option<[[f64; 2]; 4]>,
    preview: Option<ProfilePreview<'image>>,
    pub(crate) profile: TerminalProfile,
}

impl TerminalSearch<'_> {
    /// Returns final observations even if one or both frames are missing.
    #[must_use]
    pub const fn evidence(&self) -> &AnchorEvidence {
        self.shop.evidence()
    }

    /// Returns shop corners clockwise from the upper left in decoded raster-edge coordinates.
    #[must_use]
    pub const fn shop(&self) -> Option<[[f64; 2]; 4]> {
        self.shop.corners()
    }

    /// Returns clockwise selector corners without interpreting the inventory as the terminal.
    #[must_use]
    pub const fn location(&self) -> Option<[[f64; 2]; 4]> {
        self.location
    }

    /// Returns a separate proposal only when a profile can complete the measured pair.
    /// Rendering still needs independent header exclusion and explicit privacy confirmation.
    #[must_use]
    pub const fn profile_preview(&self) -> Option<&ProfilePreview<'_>> {
        self.preview.as_ref()
    }

    pub(crate) fn preview_corners(&self) -> Option<[[[f64; 2]; 4]; 2]> {
        match self.profile_preview() {
            Some(pair) => Some([pair.shop(), pair.location()]),
            None => Some([self.shop()?, self.location()?]),
        }
    }

    pub(crate) fn raster_size(&self) -> [u32; 2] {
        [self.source.width(), self.source.height()]
    }

    /// Masks the original capture for full-size review of the measured or estimated pair.
    /// The provenance identifies estimated panels and is absent for two measured frames.
    ///
    /// # Errors
    /// Refuses missing frames, conflicting header evidence and panel preparation failures.
    pub fn prepare_preview(
        &self,
        shop_size: [u32; 2],
        location_size: [u32; 2],
        limits: PanelLimits,
    ) -> Result<PreparedPanels<Option<EstimatedPanels>>, PanelRefusal> {
        let [shop, location] = self.preview_corners().ok_or(PanelRefusal::Geometry)?;
        let estimated = self.profile_preview().map(ProfilePreview::estimated);
        panel_preparation::prepare_pair(
            self.source,
            [
                PanelGeometry {
                    corners: shop,
                    output: shop_size,
                },
                PanelGeometry {
                    corners: location,
                    output: location_size,
                },
            ],
            terminal_header::exclusion(self.evidence(), shop, location)?,
            estimated,
            limits,
        )
    }
}

/// Fits both panels to the same image and final detector observations.
///
/// # Errors
/// Returns an error if any required search pass was incomplete.
pub fn find_terminal_frames<'image>(
    source: &'image ImageRaster,
    settings: AnchorSettings,
    detector: &mut dyn TextDetector,
    profile: TerminalProfile,
) -> Result<TerminalSearch<'image>, AnchorReadError> {
    let shop = find_shop_frame(source, settings, detector, profile.shop)?;
    let location = measure(source, shop.evidence(), profile.location.0)
        .filter(|field| left_of_shop(field, &shop));
    let preview = complete_pair(&shop, location, profile, source);
    Ok(TerminalSearch {
        source,
        shop,
        location,
        preview,
        profile,
    })
}

fn complete_pair<'image>(
    measured: &ShopSearch,
    location: Option<[[f64; 2]; 4]>,
    profile: TerminalProfile,
    source: &'image ImageRaster,
) -> Option<ProfilePreview<'image>> {
    let raster = [source.width(), source.height()];
    let project = |layout: FrameProfile| {
        let title = inventory_title(measured.evidence(), layout.label)?;
        profile_preview::project(title, layout, raster)
    };
    let (shop, location, estimated) = match (measured.corners(), location) {
        (Some(_), Some(_)) => return None,
        (Some(shop), None) => (
            shop,
            project(profile.location.0)?,
            EstimatedPanels::Location,
        ),
        (None, Some(field)) => (project(profile.shop.0)?, field, EstimatedPanels::Shop),
        (None, None) => (
            project(profile.shop.0)?,
            project(profile.location.0)?,
            EstimatedPanels::Both,
        ),
    };
    ProfilePreview::new(source, shop, location, estimated)
}

fn left_of_shop(field: &[[f64; 2]; 4], shop: &ShopSearch) -> bool {
    let edge = field.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    if let Some(frame) = shop.corners() {
        return frame.iter().all(|p| p[0] > edge);
    }
    shop.evidence()
        .anchors()
        .iter()
        .filter(|item| item.label() == AnchorLabel::ShopInventory)
        .all(|item| item.corners().iter().all(|p| p[0] > edge))
}

fn measure(
    source: &ImageRaster,
    evidence: &AnchorEvidence,
    profile: FrameProfile,
) -> Option<[[f64; 2]; 4]> {
    let title = inventory_title(evidence, profile.label)?;
    let corners = fit(source, profile.estimate(title)?)?;
    profile
        .plausible(title, corners, [source.width(), source.height()])
        .then_some(corners)
}

fn inventory_title(evidence: &AnchorEvidence, label: AnchorLabel) -> Option<TextAnchor> {
    const TILE_DISPLACEMENT: f64 = 0.1;
    let mut titles = evidence
        .anchors()
        .iter()
        .copied()
        .filter(|item| item.label() == label);
    let canonical = titles
        .clone()
        .reduce(|a, b| if a.corners() < b.corners() { a } else { b })?;
    let [[_, a], [_, b], [_, c], [_, d]] = canonical.corners();
    let tolerance = (d - a).min(c - b) * TILE_DISPLACEMENT;
    let same_title = |title: TextAnchor| {
        canonical
            .corners()
            .into_iter()
            .zip(title.corners())
            .all(|([x, y], [u, v])| (x - u).hypot(y - v) <= tolerance)
    };
    titles.all(same_title).then_some(canonical)
}

fn fit(source: &ImageRaster, estimate: Estimate) -> Option<[[f64; 2]; 4]> {
    let Estimate {
        left,
        top,
        width,
        height,
        margin,
        slope,
    } = estimate;
    let reference = width.min(height);
    let horizontal = |centre| {
        Axis::Horizontal.fit(
            source,
            Band {
                start: left,
                span: width,
                centre,
                slope,
                radius: margin * height,
                reference,
            },
        )
    };
    let bottom = horizontal(top + height)?;
    let top = horizontal(top)?;
    let vertical = |centre| {
        Axis::Vertical.fit(
            source,
            Band {
                start: top.at(centre),
                span: bottom.at(centre) - top.at(centre),
                centre,
                slope: 0.,
                radius: margin * width,
                reference,
            },
        )
    };
    let right = vertical(left + width)?;
    let left = vertical(left)?;
    Some([
        left.cross(&top),
        right.cross(&top),
        right.cross(&bottom),
        left.cross(&bottom),
    ])
}
