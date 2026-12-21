// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent box counts from a supplied layout and the masked shop raster.

use super::super::borders::shop;
use super::card;
use tallyline_recognition::api;
use tallyline_recognition::api::model::{CardBorder, CargoBoxes, LayoutRefusal, ListViewport};

fn outlines(cells: &[u32], x: u32, y: u32) -> bool {
    let Some(offset) = 144_u32.checked_sub(x) else {
        return false;
    };
    let column = offset % 13;
    cells.contains(&(offset / 13))
        && column <= 10
        && (42..=55).contains(&y)
        && (matches!(column, 0 | 10) || matches!(y, 42 | 55))
}

fn measure(pixel: impl Fn(u32, u32) -> bool) -> Result<CargoBoxes, LayoutRefusal> {
    let shop = shop(1, 8., |x, y| {
        if (18..=22).contains(&y) || pixel(x, y.saturating_sub(30)) {
            0xff00_0000
        } else {
            0xffdd_dddd
        }
    })
    .map_err(|_| LayoutRefusal::Viewport)?;
    let layout = api::assess_layout(&shop, ListViewport::new(10., 190., 50)?, &[card(30., 90.)])?;
    let [(0, evidence)] = layout.cargo_boxes(&shop)?[..] else {
        return Err(LayoutRefusal::Card);
    };
    Ok(evidence)
}

#[test]
fn r_ocr_9_q_boxes__only_one_unbroken_row_can_supply_the_count() {
    for count in 1..=7 {
        let cells = (0..count).collect::<Vec<_>>();
        let measured = measure(|x, y| outlines(&cells, x, y)).unwrap();
        assert_eq!(measured, CargoBoxes::Count(count as usize));
    }
    for cells in [&[0, 2][..], &[0, 1, 3], &[0, 1, 2, 3, 4, 5, 6, 7]] {
        assert_eq!(
            measure(|x, y| outlines(cells, x, y)),
            Ok(CargoBoxes::Uncertain)
        );
    }
}

#[test]
fn r_ocr_9_q_boxes__solid_blocks_missing_edges_and_isolated_ink_are_not_outlines() {
    assert_eq!(
        measure(|x, y| (134..=144).contains(&x) && (42..=55).contains(&y)),
        Ok(CargoBoxes::Uncertain)
    );
    for missing in [134, 144] {
        assert_eq!(
            measure(|x, y| x != missing && outlines(&[0, 1], x, y)),
            Ok(CargoBoxes::Uncertain)
        );
    }
    assert_eq!(
        measure(|x, y| outlines(&[0], x, y) || (x == 120 && (47..=50).contains(&y))),
        Ok(CargoBoxes::Uncertain)
    );
    for extra in [133, 145] {
        assert_eq!(
            measure(|x, y| outlines(&[0], x, y) || (x == extra && y == 57)),
            Ok(CargoBoxes::Uncertain)
        );
    }
    assert_eq!(measure(|_, _| false), Ok(CargoBoxes::Uncertain));
}

#[test]
fn r_ocr_9_q_boxes__opposite_strokes_do_not_form_a_single_outline_or_row() {
    for flipped in [134..=134, 121..=131, 140..=140] {
        let shop = shop(1, 8., |x, y| {
            if (18..=22).contains(&y) {
                0xffff_ffff
            } else if (23..=27).contains(&y) {
                0xff00_0000
            } else if !outlines(&[0, 1], x, y.saturating_sub(30)) {
                0xff80_8080
            } else if flipped.contains(&x) && (x != 140 || y == 72) {
                0xff20_2020
            } else {
                0xffdd_dddd
            }
        })
        .unwrap();
        let viewport = ListViewport::new(10., 190., 50).unwrap();
        let layout = api::assess_layout(&shop, viewport, &[card(30., 90.)]).unwrap();
        assert_eq!(
            layout.cargo_boxes(&shop).unwrap(),
            [(0, CargoBoxes::Uncertain)]
        );
    }
}

#[test]
fn r_ocr_9_q_boxes__a_row_ending_short_cannot_hide_a_lost_last_box() {
    assert_eq!(
        measure(|x, y| outlines(&[1, 2, 3], x, y)),
        Ok(CargoBoxes::Uncertain)
    );
}

#[test]
fn r_ocr_9_q_boxes__isolated_strokes_and_pinholes_do_not_enclose_a_cell() {
    assert_eq!(
        measure(|x, y| outlines(&[0], x, y) && (matches!(y, 42 | 55) || (46..=52).contains(&y))),
        Ok(CargoBoxes::Uncertain)
    );
    assert_eq!(
        measure(|x, y| (134..=144).contains(&x)
            && (42..=55).contains(&y)
            && !(x == 139 && matches!(y, 47 | 48))),
        Ok(CargoBoxes::Uncertain)
    );
}

#[test]
fn r_ocr_9_q_boxes__squashed_bands_cannot_turn_a_dash_into_a_box() {
    let shop = shop(1, 8., |x, y| {
        if (18..=22).contains(&y)
            || ((134..=144).contains(&x)
                && (38..=41).contains(&y)
                && (matches!(x, 134 | 144) || matches!(y, 38 | 41)))
        {
            0xff00_0000
        } else {
            0xffdd_dddd
        }
    })
    .unwrap();
    let viewport = ListViewport::new(10., 190., 50).unwrap();
    let layout = api::assess_layout(&shop, viewport, &[card(30., 42.)]).unwrap();
    assert_eq!(
        layout.cargo_boxes(&shop).unwrap(),
        [(0, CargoBoxes::Uncertain)]
    );
}

#[test]
fn r_ocr_9_q_boxes__counts_follow_the_slope_and_keep_the_original_indices() {
    for scale in [1, 2] {
        let factor = f64::from(scale);
        let viewport = ListViewport::new(10. * factor, 190. * factor, 50).unwrap();
        let geometry = |top: f64| {
            let sloped = |y: f64| CardBorder::Detected([y * factor, (y + 8.) * factor]);
            let mut candidate = card(top * factor, (top + 60.) * factor);
            candidate.top = sloped(top);
            candidate.bottom = sloped(top + 60.);
            candidate
        };
        let draw = |x: u32, y: u32| {
            let row = y.saturating_sub(x / 20);
            if (18..=22).contains(&row)
                || outlines(&[0], x, row.saturating_sub(30))
                || outlines(&[0, 1, 2], x, row.saturating_sub(110))
            {
                0xffcc_eeff
            } else {
                0xff10_2030
            }
        };
        let panels = shop(scale, 8., draw).unwrap();
        let cards = [geometry(110.), geometry(30.), geometry(181.)];
        let layout = api::assess_layout(&panels, viewport, &cards).unwrap();
        assert_eq!(
            layout.cargo_boxes(&panels).unwrap(),
            [(1, CargoBoxes::Count(1)), (0, CargoBoxes::Count(3))]
        );

        let masked = shop(scale, 81. * factor, draw).unwrap();
        let masked_layout = api::assess_layout(&masked, viewport, &cards).unwrap();
        assert_eq!(
            masked_layout.cargo_boxes(&masked).unwrap(),
            [(1, CargoBoxes::Uncertain), (0, CargoBoxes::Count(3))]
        );
        let other = shop(3 - scale, 8., draw).unwrap();
        assert_eq!(layout.cargo_boxes(&other), Err(LayoutRefusal::Viewport));
        let overlap =
            api::assess_layout(&panels, viewport, &[geometry(30.), geometry(80.)]).unwrap();
        assert_eq!(overlap.cargo_boxes(&panels), Err(LayoutRefusal::Card));
    }
}

#[test]
fn r_ocr_9_q_boxes__detached_horizontal_segments_cannot_replace_the_top_edge() {
    assert_eq!(
        measure(|x, y| {
            if (137..=141).contains(&x) && y <= 44 {
                y == 44
            } else {
                outlines(&[0], x, y)
            }
        }),
        Ok(CargoBoxes::Uncertain)
    );
}
