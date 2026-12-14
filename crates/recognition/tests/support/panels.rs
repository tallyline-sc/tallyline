// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds an in-memory shop panel and supplied card borders.

use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    CardBorder, CardGeometry, GeometryProvenance, PanelGeometry, PanelLimits, PanelRefusal,
    PreparedPanels, SuppliedPanels,
};
use tallyline_shared_kernel::api::model::ImageRaster;

pub(super) fn panels() -> Result<PreparedPanels, PanelRefusal> {
    prepare(PanelGeometry {
        corners: [[32., 16.], [112., 16.], [112., 116.], [32., 116.]],
        output: [160, 200],
    })
}

pub(super) fn prepare(shop: PanelGeometry) -> Result<PreparedPanels, PanelRefusal> {
    let source = ImageRaster::new(128, 128, vec![0xff20_2020; 128 * 128])
        .map_err(|_| PanelRefusal::Geometry)?;
    let supplied = SuppliedPanels {
        shop,
        location: PanelGeometry {
            corners: [[2., 16.], [30., 16.], [30., 40.], [2., 40.]],
            output: [28, 24],
        },
        header: [[0., 0.], [128., 0.], [128., 8.], [0., 8.]],
        provenance: GeometryProvenance::Manual,
    };
    api::prepare_panels(&source, &supplied, PanelLimits::default())
}

pub(super) fn card<'a>(top: f64, bottom: f64) -> CardGeometry<'a> {
    CardGeometry {
        top: CardBorder::Detected([top; 2]),
        bottom: CardBorder::Detected([bottom; 2]),
        name: Some(top + 6.0..top + 20.0),
        price_digits: &[],
    }
}
