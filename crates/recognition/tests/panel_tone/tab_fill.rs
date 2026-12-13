// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relative shop tab measurements from masked synthetic panels.

use std::ops::Range;
use tallyline_recognition::api::model::{
    LayoutRefusal, ListViewport, PanelLimits, PanelRefusal, PreparedPanels, ShopLines,
    SuppliedPanels, TabFills, ToneRegion,
};
use tallyline_recognition::api::{self, ShopDetector};
use tallyline_shared_kernel::api::model::{ImageRaster, TradeSide};

const DARK: u32 = 0xff40_4040;
const ACTIVE: u32 = 0xff80_4040;

fn region(columns: Range<u32>, rows: Range<u32>) -> ToneRegion {
    ToneRegion { columns, rows }
}

fn prepare(geometry: &SuppliedPanels, pixels: Vec<u32>) -> Result<PreparedPanels, PanelRefusal> {
    let source = ImageRaster::new(40, 22, pixels).map_err(|_| PanelRefusal::Geometry)?;
    api::prepare_panels(&source, geometry, PanelLimits::default())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_4__the_active_shop_tab_meets_both_relative_margins() {
    let fills = TabFills::new(region(0..10, 0..1), region(10..20, 0..1), 255, 128)
        .expect("adjacent tab fills");
    let viewport = ListViewport::new(1., 20., 50).expect("list below the tabs");
    for (shop, location, side) in [
        (80..90, 110..120, TradeSide::Buy),
        (90..100, 100..110, TradeSide::Sell),
    ] {
        let mut pixels = vec![DARK; 40 * 22];
        pixels[shop].fill(ACTIVE);
        pixels[location].fill(ACTIVE);
        let panels = prepare(&super::supplied(), pixels).expect("opposite location colours");
        assert_eq!(fills.compare(&panels, viewport), Some(side));
    }
}

#[test]
fn unequal_fills_compare_exact_means_even_when_most_pixels_match() {
    let mut pixels = vec![DARK; 40 * 22];
    pixels[80..84].fill(ACTIVE);
    pixels[89..91].fill(ACTIVE);
    let panels = prepare(&super::supplied(), pixels).expect("four of nine versus two of eleven");
    let viewport = ListViewport::new(1., 20., 50).expect("list below the tabs");
    for (luma, saturation, expected) in [
        (66, 33, Some(TradeSide::Buy)),
        (67, 33, None),
        (66, 34, None),
    ] {
        let fills = TabFills::new(region(0..9, 0..1), region(9..20, 0..1), luma, saturation)
            .expect("unequal tab fills");
        assert_eq!(
            fills.compare(&panels, viewport),
            expected,
            "{luma}/{saturation}"
        );
    }
}

#[test]
fn conflicting_channels_equal_saturation_and_flat_luma_give_no_side() {
    let fills =
        TabFills::new(region(0..10, 0..1), region(10..20, 0..1), 1, 1).expect("positive margins");
    let viewport = ListViewport::new(1., 20., 50).expect("list below the tabs");
    for (buy, sell) in [(ACTIVE, 0xffcc_cccc), (0xffcc_cccc, DARK), (ACTIVE, ACTIVE)] {
        let mut pixels = vec![DARK; 40 * 22];
        pixels[80..90].fill(buy);
        pixels[90..100].fill(sell);
        let panels = prepare(&super::supplied(), pixels).expect("competing tab evidence");
        assert_eq!(fills.compare(&panels, viewport), None);
    }
    let mut pixels = vec![DARK; 40 * 22];
    pixels[80..82].fill(ACTIVE);
    let flat = prepare(&super::supplied(), pixels).expect("two outliers above the white point");
    assert_eq!(fills.compare(&flat, viewport), None);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_4_r_cap_7__only_eligible_pixels_count_and_both_tabs_need_samples() {
    let mut geometry = super::supplied();
    geometry.header = [[0., 0.], [40., 0.], [40., 2.25], [0., 2.25]];
    let mut pixels = vec![DARK; 40 * 22];
    pixels[90..100].fill(ACTIVE);
    pixels[120..130].fill(ACTIVE);
    let panels = prepare(&geometry, pixels).expect("masked first row");
    let viewport = ListViewport::new(2., 20., 50).expect("two tab rows");
    for (buy, sell, expected) in [
        (0..2, 1..2, Some(TradeSide::Buy)),
        (0..1, 1..2, None),
        (1..2, 0..1, None),
    ] {
        let fills = TabFills::new(region(0..10, buy), region(10..20, sell), 255, 128)
            .expect("vertically offset fills");
        assert_eq!(fills.compare(&panels, viewport), expected);
    }
}

#[test]
fn fills_require_ordered_non_empty_columns_and_positive_margins() {
    let buy = || region(0..10, 0..1);
    let sell = || region(10..20, 0..1);
    assert!(TabFills::new(buy(), sell(), 0, 1).is_none());
    assert!(TabFills::new(buy(), sell(), 1, 0).is_none());
    assert!(TabFills::new(sell(), buy(), 1, 1).is_none());
    assert!(TabFills::new(buy(), region(9..20, 0..1), 1, 1).is_none());
    assert!(TabFills::new(region(0..0, 0..1), sell(), 1, 1).is_none());
    assert!(TabFills::new(buy(), region(10..20, 1..1), 1, 1).is_none());
}

#[test]
fn a_fill_must_fit_the_shop_and_stay_above_the_list() {
    let mut pixels = vec![DARK; 40 * 22];
    pixels[80..90].fill(ACTIVE);
    let panels = prepare(&super::supplied(), pixels).expect("visible Buy tab");
    let viewport = ListViewport::new(1.5, 20., 50).expect("fractional tab edge");
    for (buy, sell) in [
        (region(0..10, 0..2), region(10..20, 0..1)),
        (region(0..10, 0..1), region(10..20, 0..2)),
        (region(0..10, 0..1), region(10..21, 0..1)),
    ] {
        let fills = TabFills::new(buy, sell, 1, 1).expect("disjoint fills");
        assert_eq!(fills.compare(&panels, viewport), None);
    }
    let outside = ListViewport::new(1., 21., 50).expect("list taller than the panel");
    let fills = TabFills::new(region(0..10, 0..1), region(10..20, 0..1), 1, 1)
        .expect("in-bounds tab fills");
    assert_eq!(fills.compare(&panels, outside), None);
}

struct ShopText<'a>(&'a str);

impl ShopDetector for ShopText<'_> {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        lines.observe(self.0, [[1., 5.], [14., 5.], [14., 9.], [1., 9.]])
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_4__the_text_and_tab_decision_never_defaults_to_sell() {
    use tallyline_recognition::api::model::{SideDecision, ToneProfile};
    let (mut strokes, reference) = super::synthetic_reference().unwrap();
    let profile = ToneProfile::from_reference(reference, super::synthetic_limits()).unwrap();
    let good = profile.assess(reference);
    let pq = profile.assess(super::tone_sample(&strokes, 0xff41_4141, 0xffb4_b4b4).unwrap());
    strokes[50..80].fill(false);
    let clipped = profile.assess(super::tone_sample(&strokes, 0xff80_2020, 0xffff_ffff).unwrap());
    strokes.fill(false);
    let unknown = profile.assess(super::tone_sample(&strokes, 0xff80_2020, 0xffff_ffff).unwrap());
    let mut pixels = vec![DARK; 40 * 22];
    pixels[90..100].fill(ACTIVE);
    let panels = prepare(&super::supplied(), pixels).unwrap();
    let viewport = ListViewport::new(1., 20., 50).unwrap();
    let fills = TabFills::new(region(0..10, 0..1), region(10..20, 0..1), 255, 128).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[]).unwrap();
    let decide = |label, tone| {
        layout
            .read_shop_with_tabs(&panels, &mut ShopText(label), &fills, tone)
            .map(|r| r.side())
    };
    let sell = SideDecision::Resolved(TradeSide::Sell);
    assert_eq!(decide("", good), Ok(sell));
    assert_eq!(decide("NO DEMAND", good), Ok(sell));
    assert_eq!(decide("In Stock", good), Ok(SideDecision::Inconsistent));
    for suspect in [pq, clipped, unknown] {
        assert_eq!(decide("", suspect), Ok(SideDecision::Ambiguous));
        assert_eq!(decide("NO DEMAND", suspect), Ok(SideDecision::Ambiguous));
        assert_eq!(decide("IN DEMAND", suspect), Ok(sell));
        assert_eq!(
            decide("OUT OF STOCK", suspect),
            Ok(SideDecision::Inconsistent)
        );
    }
}
