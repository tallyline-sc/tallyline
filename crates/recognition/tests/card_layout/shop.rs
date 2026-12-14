// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shop header evidence in one prepared capture.

use tallyline_recognition::api::model::{
    Expansion, LayoutRefusal, ListViewport, Section, ShopLines, SideDecision,
};
use tallyline_recognition::api::{self, ShopDetector};
use tallyline_shared_kernel::api::model::{ImageRaster, TradeSide};

pub(super) struct Detector<'a>(pub(super) &'a [(&'a str, f64)]);

impl ShopDetector for Detector<'_> {
    fn read_shop(
        &mut self,
        shop: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        assert_eq!([shop.width(), shop.height()], [160, 200]);
        for &(text, y) in self.0 {
            lines.observe(text, [[8., y], [92., y], [92., y + 6.], [8., y + 6.]])?;
        }
        Ok(())
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_4__sell_stock_is_not_a_buy_header_even_on_a_clipped_card() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [super::card(150., 206.), super::card(70., 120.)];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let mut detector = Detector(&[
        ("OUT OF STOCK", 165.),
        ("IN STOCK", 14.),
        ("Out of Stock", 88.),
        ("  In  Demand  ", 42.),
    ]);
    let result = layout.read_shop(&panels, &mut detector).unwrap();
    assert_eq!(result.side(), SideDecision::Resolved(TradeSide::Sell));
    assert_eq!(result.headers().len(), 1);
    let header = &result.headers()[0];
    assert_eq!(header.section, Section::InDemand);
    assert!((header.top - 42.).abs() < f64::EPSILON);
    assert_eq!(result.section_for(1), Some(header));
    assert_eq!(result.section_for(0), None);
}

#[test]
fn the_nearest_visible_section_marks_unsupported_lists_without_inventing_a_row() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [
        super::card(151., 182.),
        super::card(112., 132.),
        super::card(39., 51.),
        super::card(73., 91.),
    ];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let result = layout
        .read_shop(
            &panels,
            &mut Detector(&[
                ("NO DEMAND x", 139.),
                ("SELLABLE CARGO X", 59.),
                ("in demand", 98.),
                ("OUT OF STOCK +", 22.),
                ("NO DEMAND", 191.),
            ]),
        )
        .unwrap();
    assert_eq!(result.side(), SideDecision::Resolved(TradeSide::Sell));
    assert_eq!(result.headers().len(), 3);
    assert_eq!(result.section_for(2), None);
    assert_eq!(
        result.section_for(3).unwrap().section,
        Section::SellableCargo
    );
    assert_eq!(result.section_for(1).unwrap().section, Section::InDemand);
    assert_eq!(result.section_for(0).unwrap().section, Section::NoDemand);
    assert_eq!(result.headers()[0].expansion, Expansion::Expanded);
    assert_eq!(result.headers()[1].expansion, Expansion::Unknown);
    assert_eq!(result.supported_indices().collect::<Vec<_>>(), [1]);
}

#[test]
fn the_quantity_label_must_be_inside_every_complete_card() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [
        super::card(150., 206.),
        super::card(70., 95.),
        super::card(102., 141.),
    ];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let first = ("SHOP QUANTITY", 78.);
    let last = ("Shop Quantity", 112.);
    let clipped = ("SHOP QUANTITY", 164.);
    let crossing = ("SHOP QUANTITY", 100.);
    let decision = |lines: &[(&str, f64)]| {
        layout
            .read_shop(&panels, &mut Detector(lines))
            .map(|r| r.side())
    };
    assert_eq!(
        decision(&[first, first, clipped, crossing]),
        Ok(SideDecision::Ambiguous)
    );
    assert_eq!(
        decision(&[first, last]),
        Ok(SideDecision::Resolved(TradeSide::Buy))
    );
    assert_eq!(
        decision(&[first, last, ("IN DEMAND", 37.)]),
        Ok(SideDecision::Inconsistent)
    );
    let empty = api::assess_layout(&panels, viewport, &[]).unwrap();
    assert_eq!(
        empty
            .read_shop(&panels, &mut Detector(&[first]))
            .unwrap()
            .side(),
        SideDecision::Ambiguous
    );
}

#[test]
fn separate_toggles_belong_only_to_headers_on_the_same_line_to_their_left() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let cards = [super::card(139., 180.), super::card(70., 95.)];
    let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
    let mut detector = BoxLines(&[
        ("+", 145., 152., 116.),
        ("OUT OF STOCK", 9., 98., 114.),
        ("X", 145., 152., 43.),
        ("IN STOCK", 9., 98., 42.),
        ("+", 1., 7., 42.),
        ("X", 145., 152., 88.),
    ]);
    let result = layout.read_shop(&panels, &mut detector).unwrap();
    assert_eq!(result.side(), SideDecision::Resolved(TradeSide::Buy));
    assert_eq!(
        result.section_for(1).unwrap().expansion,
        Expansion::Expanded
    );
    assert_eq!(
        result.section_for(0).unwrap().expansion,
        Expansion::Collapsed
    );
    assert_eq!(result.supported_indices().collect::<Vec<_>>(), [1]);
}

struct IgnoredRefusal;

impl ShopDetector for IgnoredRefusal {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        lines.observe("IN DEMAND", [[8., 41.], [50., 41.], [50., 48.], [8., 48.]])?;
        assert_eq!(
            lines.observe("other", [[0.; 2]; 4]),
            Err(LayoutRefusal::Field)
        );
        Ok(())
    }
}

#[test]
fn any_invalid_observation_refuses_the_whole_shop_read() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[]).unwrap();
    assert_eq!(
        layout.read_shop(&panels, &mut IgnoredRefusal),
        Err(LayoutRefusal::Field)
    );
    let attempt = |lines: &[(&str, f64)]| layout.read_shop(&panels, &mut Detector(lines));
    assert_eq!(
        attempt(&[("in stock", f64::NAN)]),
        Err(LayoutRefusal::Field)
    );
    assert_eq!(
        attempt(&[(&"A".repeat(4_097), 50.)]),
        Err(LayoutRefusal::FieldLimit)
    );
    let batch = vec![("other", 60.); 1_001];
    assert!(attempt(&batch[..1_000]).is_ok());
    assert_eq!(attempt(&batch), Err(LayoutRefusal::FieldLimit));
    let overlap = api::assess_layout(
        &panels,
        viewport,
        &[super::card(44., 87.), super::card(84., 130.)],
    )
    .unwrap();
    assert_eq!(
        overlap.read_shop(&panels, &mut Detector(&[])),
        Err(LayoutRefusal::Card)
    );
}

#[test]
fn conflicting_headers_cannot_choose_a_side_or_reopen_a_collapsed_list() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[super::card(100., 160.)]).unwrap();
    let result = layout
        .read_shop(
            &panels,
            &mut Detector(&[
                ("IN STOCK +", 72.),
                ("IN DEMAND ×", 44.),
                ("IN STOCK!", 33.),
            ]),
        )
        .unwrap();
    assert_eq!(result.side(), SideDecision::Inconsistent);
    assert_eq!(result.headers()[0].expansion, Expansion::Expanded);
    assert_eq!(result.headers()[1].expansion, Expansion::Collapsed);
    assert_eq!(result.supported_indices().count(), 0);
}

#[test]
fn competing_sections_over_the_same_card_have_no_order_dependent_winner() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[super::card(90., 129.)]).unwrap();
    for y in [45., 48.] {
        let mut labels = [("SELLABLE CARGO X", 45.), ("IN DEMAND X", y)];
        for _ in 0..2 {
            let r = layout.read_shop(&panels, &mut Detector(&labels)).unwrap();
            assert_eq!(r.side(), SideDecision::Resolved(TradeSide::Sell));
            assert_eq!(r.section_for(0), None);
            assert_eq!(r.supported_indices().count(), 0);
            labels.reverse();
        }
    }
}

pub(super) struct BoxLines<'a>(pub(super) &'a [(&'a str, f64, f64, f64)]);

impl ShopDetector for BoxLines<'_> {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        for &(text, x, right, y) in self.0 {
            lines.observe(text, [[x, y], [right, y], [right, y + 6.], [x, y + 6.]])?;
        }
        Ok(())
    }
}

#[test]
fn a_contradictory_toggle_cannot_reopen_a_closed_section() {
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 50).unwrap();
    let layout = api::assess_layout(&panels, viewport, &[super::card(90., 129.)]).unwrap();
    let mut detector = BoxLines(&[("IN STOCK +", 5., 95., 42.), ("X", 145., 155., 43.)]);
    let r = layout.read_shop(&panels, &mut detector).unwrap();
    assert_eq!(r.supported_indices().count(), 0);
}

#[test]
fn a_label_touching_a_sloped_border_cannot_vote_even_after_rounding() {
    use tallyline_recognition::api::model::CardBorder;
    let panels = super::panels().unwrap();
    let viewport = ListViewport::new(30., 190., 20).unwrap();
    let mut card = super::card(37., 180.);
    card.top = CardBorder::Detected([147., 37.]);
    let layout = api::assess_layout(&panels, viewport, &[card]).unwrap();
    let decide = |y| {
        layout
            .read_shop(&panels, &mut BoxLines(&[("SHOP QUANTITY", 128., 152., y)]))
            .map(|r| r.side())
    };
    assert_eq!(decide(59.), Ok(SideDecision::Ambiguous));
    assert_eq!(decide(60.), Ok(SideDecision::Resolved(TradeSide::Buy)));
}
