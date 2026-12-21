// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Measured synthetic tone evidence for panel and price checks.

use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    GeometryProvenance, PanelGeometry, PanelLimits, SuppliedPanels, ToneEvidence, ToneLimits,
    ToneProfile, ToneRegion,
};
use tallyline_shared_kernel::api::model::ImageRaster;

pub(crate) fn supplied() -> SuppliedPanels {
    SuppliedPanels {
        shop: PanelGeometry {
            corners: [[0., 2.], [20., 2.], [20., 22.], [0., 22.]],
            output: [20, 20],
        },
        location: PanelGeometry {
            corners: [[20., 2.], [40., 2.], [40., 22.], [20., 22.]],
            output: [20, 20],
        },
        header: [[0., 0.], [40., 0.], [40., 1.], [0., 1.]],
        provenance: GeometryProvenance::Manual,
    }
}

pub(crate) fn tone_sample(strokes: &[bool], body: u32, highlight: u32) -> Option<ToneEvidence> {
    let mut pixels = vec![body; 40 * 22];
    pixels.get_mut(80..100)?.fill(highlight);
    let source = ImageRaster::new(40, 22, pixels).ok()?;
    let panels = api::prepare_panels(&source, &supplied(), PanelLimits::default()).ok()?;
    let region = ToneRegion {
        columns: 0..20,
        rows: 0..20,
    };
    api::measure_tone(panels.shop(), &region, strokes)
}

pub(crate) fn synthetic_reference() -> Option<(Vec<bool>, ToneEvidence)> {
    let mut strokes = vec![false; 400];
    strokes.get_mut(..80)?.fill(true);
    let reference = tone_sample(&strokes, 0xff80_2020, 0xffff_ffff)?;
    Some((strokes, reference))
}

pub(crate) fn synthetic_limits() -> ToneLimits {
    ToneLimits {
        raised_black: 65,
        compressed_range: 100,
        reduced_white: 180,
        saturation_retained_per_mille: 500,
        excess_clipping_per_mille: 150,
        minimum_strokes: 20,
    }
}

pub(crate) fn reference_profile() -> Option<(Vec<bool>, ToneProfile, ToneEvidence)> {
    let (strokes, reference) = synthetic_reference()?;
    let profile = ToneProfile::from_reference(reference, synthetic_limits())?;
    Some((strokes, profile, reference))
}
