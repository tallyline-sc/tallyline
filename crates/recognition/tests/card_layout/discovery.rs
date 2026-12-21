// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Card discovery from the masked upright shop without supplied candidates.

use super::borders;
use tallyline_recognition::api::model::CardLayout;

#[test]
fn only_the_two_closed_cards_between_the_clipped_ones_supply_rows() {
    for scale in [1, 2] {
        for (ink, background) in [(0xffee_eeee, 0xff22_2222), (0xff00_0000, 0xffcc_cccc)] {
            let panels = borders::shop(scale, 8., |x, y| {
                if (6..152).contains(&x) && matches!(y, 40 | 44 | 92 | 96 | 144 | 148) {
                    ink
                } else {
                    background
                }
            })
            .expect("two complete cards with a clipped neighbour at each end");
            let layout = panels.discover_shop_layout().expect("bounded shop");
            assert_eq!(layout.complete_indices().count(), 2);
            assert!(matches!(
                layout.cards().last(),
                Some(CardLayout::PartialCard { .. })
            ));
        }
    }
}

#[test]
fn repeated_short_and_tall_cards_need_separate_outlines_and_a_narrow_gutter() {
    for scale in [1, 2] {
        for (edges, expected) in [
            ([40, 81, 85, 127], 2),
            ([40, 96, 100, 156], 2),
            ([40, 81, 85, 141], 0),
            ([40, 96, 112, 168], 0),
            ([40, 81, 85, 190], 0),
            ([40, 78, 82, 120], 0),
            ([40, 99, 103, 162], 0),
        ] {
            let panels = borders::shop(scale, 8., |x, y| {
                if (6..152).contains(&x) && edges.contains(&y) {
                    0xffee_eeee
                } else {
                    0xff22_2222
                }
            })
            .expect("shop with two candidate outlines");
            let layout = panels.discover_shop_layout().expect("bounded layout");
            assert_eq!(layout.complete_indices().count(), expected, "{edges:?}");
        }
    }
}

#[test]
fn an_unpaired_interval_cannot_compete_with_an_independent_outline() {
    for edges in [&[40, 88, 140][..], &[40, 92, 140], &[40, 81, 122, 126, 174]] {
        let panels = borders::shop(1, 8., |x, y| {
            if (6..152).contains(&x) && edges.contains(&y) {
                0xffee_eeee
            } else {
                0xff22_2222
            }
        })
        .expect("one regular card and a shared divider");
        let layout = panels.discover_shop_layout().expect("bounded layout");
        assert_eq!(layout.cards(), &[CardLayout::Complete]);
    }
}

#[test]
fn the_next_card_can_be_clipped_after_two_tall_cards() {
    for scale in [1, 2] {
        let panels = borders::shop(scale, 8., |x, y| {
            if (6..152).contains(&x) && matches!(y, 27 | 83 | 87 | 143 | 147) {
                0xffee_eeee
            } else {
                0xff22_2222
            }
        })
        .expect("two tall cards and a trailing top");
        let layout = panels.discover_shop_layout().expect("bounded layout");
        assert!(matches!(
            layout.cards(),
            [
                CardLayout::Complete,
                CardLayout::Complete,
                CardLayout::PartialCard { .. }
            ]
        ));
    }
}

#[test]
fn a_rejected_pair_cannot_support_a_clipped_neighbour() {
    let panels = borders::shop(2, 8., |_, y| match y {
        27 | 83 | 87 | 147 => 0xffee_eeee,
        0..=142 => 0xff11_1111,
        143 => 0xff55_5555,
        _ => 0xffaa_aaaa,
    })
    .expect("an unsupported lower edge ahead of a clipped neighbour");
    let layout = panels.discover_shop_layout().expect("bounded layout");
    assert!(layout.cards().is_empty());
}

#[test]
fn repeated_cards_cannot_bridge_an_unresolved_divider_in_the_gutter() {
    let panels = borders::shop(2, 8., |_, y| match y {
        40 | 81 | 86 | 127 => 0xffee_eeee,
        0..=83 => 0xff11_1111,
        _ => 0xff55_5555,
    })
    .expect("an unresolved divider inside the gutter");
    let layout = panels.discover_shop_layout().expect("bounded shop");
    assert!(layout.cards().is_empty());
}

#[test]
fn a_missing_reverse_edge_between_two_strokes_prevents_joining_them() {
    let panels = borders::shop(1, 8., |_, y| match y {
        44 | 92 => 0xffee_eeee,
        0..=66 => 0xff11_1111,
        _ => 0xff55_5555,
    })
    .expect("an unresolved divider between two outlines");
    let layout = panels.discover_shop_layout().expect("bounded shop");
    assert_eq!(layout.complete_indices().count(), 0);
}

#[test]
fn a_split_flank_needs_adjacent_contrast_in_one_direction() {
    for (flank, expected) in [
        ([20, 45, 70], 1),
        ([20, 20, 45], 0),
        ([45, 20, 45], 0),
        ([20, 45, 45], 0),
    ] {
        let [first, middle, last] = flank;
        let panels = borders::shop(1, 8., |_, y| {
            let luma = match y {
                0..=18 => 10,
                19..=43 | 92 => 200,
                44 => first,
                45 => middle,
                _ => last,
            };
            u32::from_be_bytes([255, luma, luma, luma])
        })
        .expect("an uneven shop background");
        let layout = panels.discover_shop_layout().expect("bounded shop");
        assert_eq!(layout.complete_indices().count(), expected, "{flank:?}");
    }
}
