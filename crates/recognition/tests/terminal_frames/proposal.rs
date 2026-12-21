// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unconfirmed source-pixel outlines for manual correction.

use tallyline_recognition::api::model::{
    AnchorLines, AnchorReadError, EstimatedPanels, PanelProposal,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

struct InventoryTitles;

impl TextDetector for InventoryTitles {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe(
            "SHOP INVENTORY",
            [
                [660.8, 108.1],
                [730.8, 108.1],
                [730.8, 118.1],
                [660.8, 118.1],
            ],
            None,
        )?;
        lines.observe(
            "YOUR INVENTORIES",
            [[136., 115.1], [217., 115.1], [217., 125.1], [136., 125.1]],
            None,
        )
    }
}

#[test]
fn measured_frames_preserve_the_shop_top_instead_of_the_estimated_title_edge() {
    let pixels = (0..1000 * 560)
        .map(|index| {
            let x = index % 1000;
            let y = index / 1000;
            if (654..880).contains(&x) && (103..492).contains(&y)
                || (136..338).contains(&x) && (128..150).contains(&y)
            {
                0xff88_8888
            } else {
                0xff44_4444
            }
        })
        .collect();
    let source = ImageRaster::new(1000, 560, pixels).unwrap();
    assert_eq!(
        api::locate_for_review(&source, &mut InventoryTitles),
        Ok(PanelProposal::Measured {
            shop: [[654, 103], [880, 103], [880, 492], [654, 492]],
            location: [[136, 128], [338, 128], [338, 150], [136, 150]],
        }),
    );
}

#[test]
fn a_title_only_proposal_marks_both_estimates_and_rounds_for_the_editor() {
    let source = ImageRaster::new(1000, 560, vec![0xff44_4444; 1000 * 560]).unwrap();
    assert_eq!(
        api::locate_for_review(&source, &mut InventoryTitles),
        Ok(PanelProposal::Estimated {
            shop: [[654, 108], [880, 108], [880, 492], [654, 492]],
            location: [[136, 128], [338, 128], [338, 150], [136, 150]],
            estimated: EstimatedPanels::Both,
        }),
    );
}
