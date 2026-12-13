// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Conservative border fitting on the raster used by the final title search.

use crate::anchor_label::AnchorLabel;
use crate::anchor_labels::{self, AnchorEvidence, AnchorReadError, TextAnchor, TextDetector};
use crate::anchor_search::AnchorSettings;
use crate::frame_edge::Axis;
use crate::shop_profile::{Estimate, ShopProfile};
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
    let corners = shop_title(&evidence).and_then(|title| {
        let corners = fit(source, profile.estimate(title)?)?;
        profile
            .plausible(title, corners, [source.width(), source.height()])
            .then_some(corners)
    });
    Ok(ShopSearch { evidence, corners })
}

fn shop_title(evidence: &AnchorEvidence) -> Option<TextAnchor> {
    const TILE_DISPLACEMENT: f64 = 0.1;
    let mut titles = evidence
        .anchors()
        .iter()
        .copied()
        .filter(|item| item.label() == AnchorLabel::ShopInventory);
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
    } = estimate;
    let reference = width.min(height);
    let vertical =
        |centre| Axis::Vertical.fit(source, top, height, centre, margin * width, reference);
    let horizontal =
        |centre| Axis::Horizontal.fit(source, left, width, centre, margin * height, reference);
    let right = vertical(left + width)?;
    let bottom = horizontal(top + height)?;
    let left = vertical(left)?;
    let top = horizontal(top)?;
    Some([
        left.cross(&top),
        right.cross(&top),
        right.cross(&bottom),
        left.cross(&bottom),
    ])
}
