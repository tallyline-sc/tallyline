// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Conservative exclusion from both headings in the final detector pass.

use crate::anchor_evidence::AnchorEvidence;
use crate::anchor_label::AnchorLabel;
use crate::panel_geometry::PanelRefusal;
use crate::privacy_mask::PrivacyMask;

type Corners = [[f64; 2]; 4];

fn unique(evidence: &AnchorEvidence, label: AnchorLabel) -> Result<Corners, PanelRefusal> {
    let mut titles = evidence
        .anchors()
        .iter()
        .filter(|item| item.label() == label);
    let first = titles.next().ok_or(PanelRefusal::Geometry)?.corners();
    if titles.any(|item| item.corners() != first) {
        return Err(PanelRefusal::PrivacyExtent);
    }
    Ok(first)
}

/// Requires a single commodity heading over the left inventory for automatic screening.
pub(crate) fn over_inventory(evidence: &AnchorEvidence) -> bool {
    let Ok(header) = unique(evidence, AnchorLabel::Commodities) else {
        return false;
    };
    let Ok(inventory) = unique(evidence, AnchorLabel::YourInventories) else {
        return false;
    };
    let left = |quad: Corners| quad[0][0].max(quad[3][0]);
    let right = |quad: Corners| quad[1][0].min(quad[2][0]);
    left(header).max(left(inventory)) < right(header).min(right(inventory))
}

/// Requires a strict gap at both ends of the pixel span extended for bilinear neighbours.
fn check_span(mask: &PrivacyMask, edge: Corners, panel: Corners) -> Result<(), PanelRefusal> {
    let line = PrivacyMask::boundary(edge[0], edge[1]).ok_or(PanelRefusal::Geometry)?;
    let left = panel[0][0].min(panel[3][0]).floor() - 1.;
    let right = panel[1][0].max(panel[2][0]).ceil() + 1.;
    if !mask.extends_below(&line, left) || !mask.extends_below(&line, right) {
        return Err(PanelRefusal::PrivacyExtent);
    }
    Ok(())
}

fn clear_of_title(header: Corners, title: Corners) -> bool {
    let header_left = header[0][0].min(header[3][0]);
    let header_right = header[1][0].max(header[2][0]);
    if header_left > title[1][0].max(title[2][0]) || header_right < title[0][0].min(title[3][0]) {
        return true;
    }
    PrivacyMask::boundary(title[0], title[1])
        .is_some_and(|edge| header.into_iter().all(|point| edge.above(point)))
}

pub(crate) fn exclusion(
    evidence: &AnchorEvidence,
    panel: Corners,
    location: Corners,
) -> Result<Corners, PanelRefusal> {
    let inventory = unique(evidence, AnchorLabel::YourInventories)?;
    let shop = unique(evidence, AnchorLabel::ShopInventory)?;
    let top = PrivacyMask::boundary(inventory[0], shop[1]).ok_or(PanelRefusal::Geometry)?;
    let left = inventory[3];
    let right = shop[2];
    let mask = PrivacyMask::boundary(left, right).ok_or(PanelRefusal::Geometry)?;
    check_span(&mask, inventory, location)?;
    check_span(&mask, shop, panel)?;
    check_span(&mask, panel, panel)?;
    if !location.into_iter().all(|point| mask.provably_below(point)) {
        return Err(PanelRefusal::PrivacyExtent);
    }
    for anchor in evidence.anchors() {
        if anchor.label() != AnchorLabel::Commodities {
            continue;
        }
        let header = anchor.corners();
        if !clear_of_title(header, inventory)
            || !clear_of_title(header, shop)
            || !header
                .into_iter()
                .all(|point| top.above(point) && mask.above(point))
        {
            return Err(PanelRefusal::PrivacyExtent);
        }
    }
    Ok([[left[0], 0.], [right[0], 0.], right, left])
}
