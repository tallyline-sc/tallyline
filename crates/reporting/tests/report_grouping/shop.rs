// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A synthetic shop viewport for the public reporting tests.

use tallyline_recognition::api::model::{
    CardBorder, CardGeometry, GeometryProvenance, LayoutRefusal, ListViewport, PanelGeometry,
    PanelLimits, ShopLines, ShopReading, SuppliedPanels,
};
use tallyline_recognition::api::{self, ShopDetector};
use tallyline_shared_kernel::api::model::ImageRaster;

struct Headings<'a>(&'a [(&'a str, f64)]);

impl ShopDetector for Headings<'_> {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        for &(heading, y) in self.0 {
            lines.observe(heading, [[8., y], [90., y], [90., y + 6.], [8., y + 6.]])?;
        }
        Ok(())
    }
}

pub(super) fn expanded() -> Result<ShopReading, String> {
    with_heading("OUT OF STOCK x")
}

pub(super) fn with_heading(heading: &str) -> Result<ShopReading, String> {
    read(&[("IN STOCK x", 20.), (heading, 60.)], &[])
}

pub(super) fn with_card(bottom: f64) -> Result<ShopReading, String> {
    read_card(
        &[("IN STOCK x", 20.), ("OUT OF STOCK x", 60.)],
        bottom,
        75.0..81.0,
    )
}

pub(super) fn clipped_name() -> Result<ShopReading, String> {
    read_card(
        &[("IN STOCK x", 20.), ("OUT OF STOCK x", 60.)],
        110.,
        93.0..102.0,
    )
}

pub(super) fn sell() -> Result<ShopReading, String> {
    read_card(
        &[
            ("SELLABLE CARGO x", 20.),
            ("IN DEMAND x", 40.),
            ("NO DEMAND x", 60.),
        ],
        90.,
        75.0..81.0,
    )
}

fn read_card(
    headings: &[(&str, f64)],
    bottom: f64,
    name: std::ops::Range<f64>,
) -> Result<ShopReading, String> {
    let card = CardGeometry {
        top: CardBorder::Detected([70.; 2]),
        bottom: CardBorder::Detected([bottom; 2]),
        name: Some(name),
        price_digits: &[],
    };
    read(headings, &[card])
}

fn read(headings: &[(&str, f64)], cards: &[CardGeometry<'_>]) -> Result<ShopReading, String> {
    let image = ImageRaster::new(160, 120, vec![0xff20_2020; 160 * 120])
        .map_err(|error| format!("test image: {error:?}"))?;
    let geometry = SuppliedPanels {
        shop: PanelGeometry {
            corners: [[48., 12.], [148., 12.], [148., 112.], [48., 112.]],
            output: [100, 100],
        },
        location: PanelGeometry {
            corners: [[4., 12.], [40., 12.], [40., 36.], [4., 36.]],
            output: [36, 24],
        },
        header: [[0., 0.], [160., 0.], [160., 8.], [0., 8.]],
        provenance: GeometryProvenance::Manual,
    };
    let panels = api::prepare_panels(&image, &geometry, PanelLimits::default())
        .map_err(|error| format!("rectified panels: {error:?}"))?;
    api::assess_layout(
        &panels,
        ListViewport::new(10., 95., 50).map_err(|error| format!("viewport: {error:?}"))?,
        cards,
    )
    .map_err(|error| format!("shop layout: {error:?}"))?
    .read_shop(&panels, &mut Headings(headings))
    .map_err(|error| format!("section headings: {error:?}"))
}
