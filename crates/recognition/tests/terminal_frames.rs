// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Paired title evidence for the shop and first inventory selector.

use tallyline_recognition::api::model::{
    AnchorLines, AnchorReadError, AnchorSettings, EstimatedPanels, LocationProfile, ShopProfile,
    TerminalProfile,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::{ImageRaster, InvalidRaster};

const WIDTH: u32 = 720;
const HEIGHT: u32 = 360;
const LEFT_TITLE: [[f64; 2]; 4] = [[60., 55.], [140., 55.], [140., 65.], [60., 65.]];
const SHOP_TITLE: [[f64; 2]; 4] = [[482., 59.], [562., 59.], [562., 69.], [482., 69.]];
const SHOP: [[f64; 2]; 4] = [[462., 45.], [662., 45.], [662., 305.], [462., 305.]];
const SELECTOR: [[f64; 2]; 4] = [[55., 71.], [255., 71.], [255., 95.], [55., 95.]];

struct Titles {
    calls: usize,
}

impl TextDetector for Titles {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        self.calls += 1;
        lines.observe("SHOP INVENTORY", SHOP_TITLE, Some(10.))?;
        lines.observe("YOUR INVENTORIES", LEFT_TITLE, Some(10.))?;
        lines.observe("SELECT LOCATION", SELECTOR, None)
    }
}

fn profile() -> Option<TerminalProfile> {
    Some(TerminalProfile {
        shop: ShopProfile::new([20., 14.], 80., [200., 260.], 0.1)?,
        location: LocationProfile::new([5., 16.], 80., [200., 24.], 0.1)?,
    })
}

fn capture() -> Result<ImageRaster, InvalidRaster> {
    let pixels = (0..WIDTH * HEIGHT)
        .map(|p| {
            let x = p % WIDTH;
            let y = p / WIDTH;
            if (462..662).contains(&x) && (45..305).contains(&y) {
                0xff88_8888
            } else if (55..255).contains(&x) && (71..95).contains(&y) {
                0xff33_3333
            } else if (55..255).contains(&x) && (99..123).contains(&y) {
                0xffff_ffff
            } else {
                0xff44_4444
            }
        })
        .collect();
    ImageRaster::new(WIDTH, HEIGHT, pixels)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_2__one_pass_finds_the_shop_and_only_the_first_dropdown() {
    let mut titles = Titles { calls: 0 };
    let source = capture().unwrap();
    let search = api::find_terminal_frames(
        &source,
        AnchorSettings::default(),
        &mut titles,
        profile().unwrap(),
    )
    .unwrap();
    assert_eq!(titles.calls, 1);
    assert_eq!(search.evidence().anchors().len(), 2);
    assert_eq!(search.shop(), Some(SHOP));
    assert_eq!(search.location(), Some(SELECTOR));
    assert!(search.profile_preview().is_none());
}

#[test]
fn the_selector_follows_a_tilted_title_in_either_direction() {
    struct Tilt(f64);
    impl TextDetector for Tilt {
        fn read_tile(
            &mut self,
            _: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            let corners = LEFT_TITLE.map(|[x, y]| [x, y + self.0 * (x - 55.)]);
            lines.observe("YOUR INVENTORIES", corners, Some(10.))
        }
    }

    for slope in [0.05, -0.05] {
        let pixels = (0..WIDTH * HEIGHT)
            .map(|p| {
                let x = p % WIDTH;
                let y = f64::from(p / WIDTH) + 0.5 - slope * (f64::from(x) + 0.5 - 55.);
                if (55..255).contains(&x) && (71.0..95.0).contains(&y) {
                    0xffaa_aaaa
                } else {
                    0xff22_2222
                }
            })
            .collect();
        let image = ImageRaster::new(WIDTH, HEIGHT, pixels).unwrap();
        let search = api::find_terminal_frames(
            &image,
            AnchorSettings::default(),
            &mut Tilt(slope),
            profile().unwrap(),
        )
        .unwrap();
        assert_eq!(search.shop(), None);
        let corners = search.location().expect("sloping selector");
        for ([x, y], [u, v]) in corners.into_iter().zip(SELECTOR) {
            assert!(
                (x - u).hypot(y - v - slope * (u - 55.)) < 0.75,
                "{corners:?}"
            );
        }
    }
}

#[test]
fn a_title_can_align_with_the_left_edge_but_must_end_above_the_selector() {
    struct Aligned(f64);
    impl TextDetector for Aligned {
        fn read_tile(
            &mut self,
            _: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            let corners = [[55., 55.], [135., 55.], [135., self.0], [55., self.0]];
            lines.observe("YOUR INVENTORIES", corners, Some(10.))
        }
    }

    let image = capture().unwrap();
    let mut layout = profile().unwrap();
    layout.location = LocationProfile::new([0., 16.], 80., [200., 24.], 0.1).unwrap();
    let find = |end| {
        api::find_terminal_frames(&image, AnchorSettings::default(), &mut Aligned(end), layout)
            .unwrap()
            .location()
    };
    assert_eq!(find(65.), Some(SELECTOR));
    assert_eq!(find(72.), None);
}

#[test]
fn a_selector_in_the_shop_column_cannot_become_location_evidence() {
    struct Misplaced;
    impl TextDetector for Misplaced {
        fn read_tile(
            &mut self,
            _: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            lines.observe("SHOP INVENTORY", SHOP_TITLE, Some(10.))?;
            let wrong = LEFT_TITLE.map(|[x, y]| [x + 407., y + 60.]);
            lines.observe("YOUR INVENTORIES", wrong, Some(10.))
        }
    }

    for shop in [Some(SHOP), None] {
        let pixels = (0..WIDTH * HEIGHT)
            .map(|p| {
                let x = p % WIDTH;
                let y = p / WIDTH;
                if (462..662).contains(&x) && (131..155).contains(&y) {
                    0xff00_0000
                } else if shop.is_some() && (462..662).contains(&x) && (45..305).contains(&y) {
                    0xff88_8888
                } else {
                    0xff44_4444
                }
            })
            .collect();
        let source = ImageRaster::new(WIDTH, HEIGHT, pixels).unwrap();
        let search = api::find_terminal_frames(
            &source,
            AnchorSettings::default(),
            &mut Misplaced,
            profile().unwrap(),
        )
        .unwrap();
        assert_eq!(search.shop(), shop);
        assert_eq!(search.location(), None);
        assert!(search.profile_preview().is_none());
    }
}

#[test]
fn a_native_retry_never_keeps_the_earlier_field_or_a_disputed_title() {
    struct Changed {
        calls: usize,
        second: Option<f64>,
    }

    impl TextDetector for Changed {
        fn read_tile(
            &mut self,
            tile: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            self.calls += 1;
            if tile.height() != HEIGHT {
                return lines.observe(
                    "YOUR INVENTORIES",
                    LEFT_TITLE.map(|[x, y]| [x / 2., y / 2.]),
                    None,
                );
            }
            lines.observe("SHOP INVENTORY", SHOP_TITLE, Some(10.))?;
            if let Some(shift) = self.second {
                lines.observe("YOUR INVENTORIES", LEFT_TITLE, Some(10.))?;
                let other = LEFT_TITLE.map(|[x, y]| [x + shift, y]);
                lines.observe("YOUR INVENTORIES", other, Some(10.))?;
            }
            Ok(())
        }
    }

    let image = capture().unwrap();
    let settings = AnchorSettings::new(HEIGHT / 2, 2048, 8).unwrap();
    for (second, expected) in [(None, None), (Some(0.5), Some(SELECTOR)), (Some(35.), None)] {
        let mut detector = Changed { calls: 0, second };
        let search =
            api::find_terminal_frames(&image, settings, &mut detector, profile().unwrap()).unwrap();
        assert_eq!(detector.calls, 2);
        assert_eq!(search.shop(), Some(SHOP));
        assert_eq!(search.location(), expected);
        assert!(search.profile_preview().is_none());
    }
}

#[test]
fn an_unrepresentable_rise_never_places_the_heading_inside_the_selector() {
    for rise in [0., -1., f64::NAN, f64::INFINITY, f64::from_bits(1)] {
        assert!(LocationProfile::new([5., rise], 80., [200., 24.], 0.1).is_none());
    }
}

#[test]
fn missing_edges_offer_a_distinct_profile_preview_below_the_shop_title() {
    let source =
        ImageRaster::new(WIDTH, HEIGHT, vec![0xff44_4444; (WIDTH * HEIGHT) as usize]).unwrap();
    let result = api::find_terminal_frames(
        &source,
        AnchorSettings::default(),
        &mut Titles { calls: 0 },
        profile().unwrap(),
    )
    .unwrap();
    assert!(result.shop().is_none());
    assert!(result.location().is_none());
    let preview = result.profile_preview().expect("two unambiguous titles");
    assert_eq!(
        preview.shop(),
        [[462., 59.], [662., 59.], [662., 305.], [462., 305.]]
    );
    assert_eq!(preview.location(), SELECTOR);
    assert_eq!(preview.estimated(), EstimatedPanels::Both);
}

#[test]
fn the_profile_can_only_complete_a_missing_frame() {
    let source = capture().unwrap();
    for estimate in [EstimatedPanels::Shop, EstimatedPanels::Location] {
        let pixels = (0..WIDTH * HEIGHT)
            .zip(source.argb())
            .map(|(p, &colour)| {
                let on_left = p % WIDTH < WIDTH / 2;
                if on_left == (estimate == EstimatedPanels::Location) {
                    0xff44_4444
                } else {
                    colour
                }
            })
            .collect();
        let image = ImageRaster::new(WIDTH, HEIGHT, pixels).unwrap();
        let search = api::find_terminal_frames(
            &image,
            AnchorSettings::default(),
            &mut Titles { calls: 0 },
            profile().unwrap(),
        )
        .unwrap();
        let preview = search.profile_preview().unwrap();
        assert_eq!(preview.estimated(), estimate);
        if estimate == EstimatedPanels::Shop {
            assert_eq!(search.location(), Some(preview.location()));
            assert_eq!(preview.shop()[0], [462., 59.]);
            assert_eq!(search.shop(), None);
        } else {
            assert_eq!(search.shop(), Some(preview.shop()));
            assert_eq!(preview.location(), SELECTOR);
            assert_eq!(search.location(), None);
        }
    }
}

#[test]
fn a_profile_cannot_hide_a_clipped_capture_or_an_oversized_estimate() {
    let source =
        ImageRaster::new(WIDTH, HEIGHT, vec![0xff44_4444; (WIDTH * HEIGHT) as usize]).unwrap();
    for height in [340., 9_000.] {
        let mut layout = profile().unwrap();
        layout.shop = ShopProfile::new([20., 14.], 80., [200., height], 0.1).unwrap();
        let search = api::find_terminal_frames(
            &source,
            AnchorSettings::default(),
            &mut Titles { calls: 0 },
            layout,
        )
        .unwrap();
        assert!(search.profile_preview().is_none());
    }
}

#[test]
fn an_estimated_shop_must_still_match_the_profile_after_the_header_cut() {
    let source =
        ImageRaster::new(WIDTH, HEIGHT, vec![0xff44_4444; (WIDTH * HEIGHT) as usize]).unwrap();
    let mut layout = profile().unwrap();
    layout.shop = ShopProfile::new([20., 45.], 80., [200., 260.], 0.1).unwrap();
    let search = api::find_terminal_frames(
        &source,
        AnchorSettings::default(),
        &mut Titles { calls: 0 },
        layout,
    )
    .unwrap();
    assert!(search.profile_preview().is_none());
}

#[path = "terminal_frames/header.rs"]
mod header;
