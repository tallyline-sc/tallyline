// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Title consistency and four-sided fits in decoded image coordinates.

use crate::anchor_evidence::{AnchorEvidence, TextAnchor};
use crate::anchor_label::AnchorLabel;
use crate::frame_edge::{Axis, Band};
use crate::shop_profile::{Estimate, FrameProfile};
use tallyline_shared_kernel::api::model::ImageRaster;

pub(crate) fn measure(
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

pub(crate) fn inventory_title(evidence: &AnchorEvidence, label: AnchorLabel) -> Option<TextAnchor> {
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
