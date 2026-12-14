// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-capture completeness at the shop viewport boundary.

#[path = "card_layout/borders.rs"]
mod borders;
#[path = "support/catalogue.rs"]
mod catalogue;
#[path = "card_layout/fields.rs"]
mod fields;
#[path = "card_layout/location.rs"]
mod location;
#[path = "card_layout/shop.rs"]
mod shop;
mod support;
#[path = "card_layout/text_height.rs"]
mod text_height;

use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    CardBorder, CardGeometry, CardLayout, GeometryProvenance, LayoutRefusal, ListViewport,
    PanelGeometry, PanelLimits, PanelRefusal, PreparedPanels, SuppliedPanels,
};
use tallyline_shared_kernel::api::model::ImageRaster;

fn panels() -> Result<PreparedPanels, PanelRefusal> {
    prepare(PanelGeometry {
        corners: [[32., 16.], [112., 16.], [112., 116.], [32., 116.]],
        output: [160, 200],
    })
}

fn prepare(shop: PanelGeometry) -> Result<PreparedPanels, PanelRefusal> {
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

fn card<'a>(top: f64, bottom: f64) -> CardGeometry<'a> {
    CardGeometry {
        top: CardBorder::Detected([top; 2]),
        bottom: CardBorder::Detected([bottom; 2]),
        name: Some(top + 6.0..top + 20.0),
        price_digits: &[],
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_17__a_cut_border_excludes_the_whole_card_despite_visible_fields() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let mut lower_cut = card(112., 192.);
    lower_cut.bottom = CardBorder::Estimated([192.; 2]);
    let mut upper_cut = card(22., 102.);
    upper_cut.top = CardBorder::Estimated([22.; 2]);
    for (geometry, name_for_gap) in [(lower_cut, true), (upper_cut, false)] {
        let layout = api::assess_layout(&panels, viewport, &[geometry]).unwrap();
        assert_eq!(layout.cards(), &[CardLayout::PartialCard { name_for_gap }]);
        assert_eq!(layout.complete_indices().count(), 0);
    }
    let complete = api::assess_layout(&panels, viewport, &[card(34., 114.)]).unwrap();
    assert_eq!(complete.complete_indices().collect::<Vec<_>>(), [0]);
}

#[test]
fn observed_endpoints_need_clearance_even_when_the_estimate_would_fit() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let mut tilted = card(35., 115.);
    tilted.top = CardBorder::Detected([35., 34.]);
    let mut estimated = card(34., 114.);
    estimated.bottom = CardBorder::Estimated([114.; 2]);
    for geometry in [tilted, estimated, card(106.01, 186.01), card(30., 70.)] {
        let layout = api::assess_layout(&panels, viewport, &[geometry]).unwrap();
        assert_eq!(
            layout.cards(),
            &[CardLayout::PartialCard { name_for_gap: true }]
        );
    }
    for (top, bottom) in [(34., 114.), (106., 186.), (32., 72.)] {
        let layout = api::assess_layout(&panels, viewport, &[card(top, bottom)]).unwrap();
        assert_eq!(layout.cards(), &[CardLayout::Complete]);
    }
}

#[test]
fn masking_through_the_second_name_line_cannot_leave_a_gap_witness() {
    let panels = panels().unwrap();
    let mut geometry = card(10., 90.);
    geometry.name = Some(16.0..46.0);
    for start in [13., 28., 46.] {
        let viewport = ListViewport::new(start, 190., 50).unwrap();
        let layout =
            api::assess_layout(&panels, viewport, std::slice::from_ref(&geometry)).unwrap();
        assert_eq!(
            layout.cards(),
            &[CardLayout::PartialCard {
                name_for_gap: false
            }]
        );
    }
}

#[test]
fn invalid_or_excessive_geometry_refuses_the_whole_layout() {
    let panels = panels().unwrap();
    for (top, bottom, margin) in [
        (f64::NAN, 190., 50),
        (30., f64::INFINITY, 50),
        (30., 30., 50),
        (-1., 190., 50),
        (0., 190., 0),
        (0., 190., 500),
    ] {
        assert_eq!(
            ListViewport::new(top, bottom, margin),
            Err(LayoutRefusal::Viewport)
        );
    }
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let outside = ListViewport::new(30., 201., 50).unwrap();
    assert_eq!(
        api::assess_layout(&panels, outside, &[]),
        Err(LayoutRefusal::Viewport)
    );
    let good = card(40., 100.);
    for invalid in [
        card(112., f64::NAN),
        card(145., 144.),
        card(0., f64::from_bits(1)),
    ] {
        assert_eq!(
            api::assess_layout(&panels, viewport, &[good.clone(), invalid]),
            Err(LayoutRefusal::Card)
        );
    }
    let too_many = vec![good; 129];
    assert_eq!(
        api::assess_layout(&panels, viewport, &too_many),
        Err(LayoutRefusal::CardLimit)
    );
}

#[test]
fn complete_indices_follow_the_screen_while_partial_findings_keep_their_source() {
    let panels = panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let candidates = [card(104., 164.), card(170., 230.), card(40., 100.)];
    let layout = api::assess_layout(&panels, viewport, &candidates).unwrap();
    assert_eq!(layout.complete_indices().collect::<Vec<_>>(), [2, 0]);
    assert_eq!(
        layout.cards()[1],
        CardLayout::PartialCard {
            name_for_gap: false
        }
    );
}
