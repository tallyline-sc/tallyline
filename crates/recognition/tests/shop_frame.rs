// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole-frame shop border measurements from the final inventory title.

use tallyline_recognition::api::model::{
    AnchorLines, AnchorReadError, AnchorSettings, LocateMiss, ShopProfile,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::{ImageRaster, InvalidRaster};

const WIDTH: u32 = 720;
const HEIGHT: u32 = 360;
const TITLE: [[f64; 2]; 4] = [[482., 59.], [562., 61.], [562., 73.], [482., 71.]];
const SHOP: [[f64; 2]; 4] = [[462., 45.], [662., 50.], [675., 313.], [455., 308.]];
const OUTLINE: [[f64; 2]; 4] = [[462.5, 45.5], [662.5, 45.5], [662.5, 305.5], [462.5, 305.5]];

struct Detector;

impl TextDetector for Detector {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        lines.observe("SHOP INVENTORY", TITLE, Some(10.))
    }
}

fn profile() -> Option<ShopProfile> {
    ShopProfile::new([20., 14.], 80., [200., 260.], 0.1)
}

fn raster(invert: bool) -> Result<ImageRaster, InvalidRaster> {
    from_luma(|x, y| {
        let px = f64::from(x) + 0.5;
        let py = f64::from(y) + 0.5;
        let inside = px >= 462. - (py - 45.) * 7. / 263.
            && px < 662. + (py - 50.) * 13. / 263.
            && py >= 45. + (px - 462.) * 5. / 200.
            && py < 308. + (px - 455.) * 5. / 220.;
        let distractor = (5..420).contains(&x) && (15..330).contains(&y);
        let code = if inside {
            56
        } else if distractor {
            255
        } else {
            40
        };
        if invert { 255 - code } else { code }
    })
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_17__shop_frame_follows_local_skew_on_both_polarities() {
    for invert in [false, true] {
        let search = api::find_shop_frame(
            &raster(invert).unwrap(),
            AnchorSettings::default(),
            &mut Detector,
            profile().unwrap(),
        )
        .unwrap();
        let corners = search.corners().expect("four supported edges");
        for ([x, y], [u, v]) in corners.into_iter().zip(SHOP) {
            assert!((x - u).hypot(y - v) < 1., "{corners:?}");
        }
    }
}

fn from_luma(mut code: impl FnMut(u32, u32) -> u32) -> Result<ImageRaster, InvalidRaster> {
    let mut pixels = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            pixels.push(0xff00_0000 | (code(x, y) * 0x0001_0101));
        }
    }
    ImageRaster::new(WIDTH, HEIGHT, pixels)
}

fn outline(x: u32, y: u32, offset: u32) -> bool {
    let left = 462 + offset;
    let top = 45 + offset;
    let right = 662 - offset;
    let bottom = 305 - offset;
    ((left..=right).contains(&x) && (y == top || y == bottom))
        || ((top..=bottom).contains(&y) && (x == left || x == right))
}

#[test]
fn thin_strokes_fit_but_interrupted_or_competing_borders_do_not() {
    let find = |source: &ImageRaster| {
        api::find_shop_frame(
            source,
            AnchorSettings::default(),
            &mut Detector,
            profile().unwrap(),
        )
        .unwrap()
    };
    let frame = from_luma(|x, y| if outline(x, y, 0) { 165 } else { 35 });
    let corners = find(&frame.unwrap()).corners().unwrap();
    assert_eq!(corners, OUTLINE);
    for source in [
        from_luma(|_, _| 90),
        from_luma(|x, y| {
            if outline(x, y, 0) || outline(x, y, 2) {
                90
            } else {
                40
            }
        }),
        from_luma(|x, y| if outline(x, y, 0) && x != 462 { 90 } else { 40 }),
        from_luma(|x, y| {
            if outline(x, y, 0) && !(x == 662 && y < 130) {
                90
            } else {
                40
            }
        }),
        from_luma(|x, y| {
            if outline(x, y, 0) || outline(x, y, 7) {
                90
            } else {
                40
            }
        }),
        from_luma(|x, y| {
            if outline(x, y, 0) || outline(x, y, 7) {
                if x == 462 || x == 662 || y == 45 || y == 305 {
                    220
                } else {
                    95
                }
            } else {
                40
            }
        }),
    ] {
        let search = find(&source.unwrap());
        assert!(search.corners().is_none(), "{search:?}");
        assert_eq!(
            search.evidence().after_failed_location(),
            LocateMiss::NotLocated
        );
    }
}

struct Repeated {
    shift: f64,
    reverse: bool,
}

impl TextDetector for Repeated {
    fn read_tile(
        &mut self,
        _: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        let shifted = TITLE.map(|[x, y]| [x + self.shift, y]);
        let pair = if self.reverse {
            [shifted, TITLE]
        } else {
            [TITLE, shifted]
        };
        for corners in pair {
            lines.observe("SHOP INVENTORY", corners, Some(10.))?;
        }
        Ok(())
    }
}

#[test]
fn repeated_observations_of_the_same_title_agree_but_distinct_titles_never_race() {
    let source = raster(false).unwrap();
    let search = |shift, reverse| {
        api::find_shop_frame(
            &source,
            AnchorSettings::default(),
            &mut Repeated { shift, reverse },
            profile().unwrap(),
        )
        .unwrap()
    };
    let expected = search(0., false).corners().unwrap();
    for reverse in [false, true] {
        let repeated = search(0.5, reverse);
        assert_eq!(repeated.evidence().anchors().len(), 2);
        assert_eq!(repeated.corners(), Some(expected));
        assert!(search(-120., reverse).corners().is_none());
    }
}

struct Retry {
    fail_native: bool,
    native_shop: bool,
}

impl TextDetector for Retry {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        if tile.height() != HEIGHT {
            return lines.observe(
                "SHOP INVENTORY",
                TITLE.map(|[x, y]| [x * 0.5, y * 0.5]),
                None,
            );
        }
        if self.fail_native {
            return Err(AnchorReadError::Detector);
        }
        if self.native_shop {
            lines.observe("SHOP INVENTORY", TITLE, Some(10.))
        } else {
            lines.observe("YOUR INVENTORIES", TITLE, Some(10.))
        }
    }
}

#[test]
fn the_fit_uses_only_the_last_complete_inventory_read() {
    let source = raster(false).unwrap();
    let search = |fail_native, native_shop| {
        api::find_shop_frame(
            &source,
            AnchorSettings::new(HEIGHT / 2, 2048, 8).unwrap(),
            &mut Retry {
                fail_native,
                native_shop,
            },
            profile().unwrap(),
        )
    };
    assert_eq!(search(true, true), Err(AnchorReadError::Detector));
    assert!(search(false, false).unwrap().corners().is_none());
    assert!(search(false, true).unwrap().corners().is_some());
}

#[test]
fn an_implausible_aspect_ratio_cannot_produce_a_frame() {
    let source = from_luma(|x, y| {
        if (462..680).contains(&x) && (45..285).contains(&y) {
            0
        } else {
            80
        }
    });
    assert!(
        api::find_shop_frame(
            &source.unwrap(),
            AnchorSettings::default(),
            &mut Detector,
            profile().unwrap()
        )
        .unwrap()
        .corners()
        .is_none()
    );
    for tolerance in [0., -0.1, 0.25, 1., f64::NAN, f64::INFINITY] {
        assert!(ShopProfile::new([20., 14.], 80., [200., 260.], tolerance).is_none());
    }
    for width in [0., -1., 181., f64::NAN, f64::INFINITY] {
        assert!(ShopProfile::new([20., 14.], width, [200., 260.], 0.1).is_none());
    }
    for dimensions in [[f64::MAX, 0.1], [1., f64::MIN_POSITIVE / 8.]] {
        assert!(ShopProfile::new([0., 0.], 1., dimensions, 0.1).is_none());
    }
    assert!(ShopProfile::new([0., 0.], f64::MIN_POSITIVE, [f64::MAX; 2], 0.1).is_none());
}

#[test]
fn a_one_code_ripple_cannot_hide_a_distinct_shop_outline() {
    let source = from_luma(|x, y| {
        if outline(x, y, 0) {
            165
        } else {
            35 + (x + y) % 2
        }
    })
    .unwrap();
    let search = api::find_shop_frame(
        &source,
        AnchorSettings::default(),
        &mut Detector,
        profile().unwrap(),
    )
    .unwrap();
    assert_eq!(search.corners(), Some(OUTLINE));
}

#[test]
fn detached_marks_near_a_possible_frame_are_not_continuous_edges() {
    let marks = |start: u32, length: u32| {
        (0..32)
            .map(|i| start + (length * (2 * i + 1)) / 64)
            .collect::<Vec<_>>()
    };
    let columns = marks(462, 200);
    let rows = marks(45, 260);
    let source = from_luma(|x, y| {
        if outline(x, y, 0) && (columns.contains(&x) || rows.contains(&y)) {
            165
        } else {
            35
        }
    })
    .unwrap();
    let search = api::find_shop_frame(
        &source,
        AnchorSettings::default(),
        &mut Detector,
        profile().unwrap(),
    )
    .unwrap();
    assert!(search.corners().is_none());
}

#[test]
fn the_title_box_must_stay_on_the_expected_header_line() {
    struct Stretched([[f64; 2]; 4]);
    impl TextDetector for Stretched {
        fn read_tile(
            &mut self,
            _: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            lines.observe("SHOP INVENTORY", self.0, Some(10.))
        }
    }
    let source = raster(false).unwrap();
    for corners in [
        [[482., 59.], [562., 210.], [562., 222.], [482., 71.]],
        [[482., 59.], [562., 59.], [562., 149.], [482., 149.]],
    ] {
        let result = api::find_shop_frame(
            &source,
            AnchorSettings::default(),
            &mut Stretched(corners),
            profile().unwrap(),
        )
        .unwrap();
        assert!(result.corners().is_none(), "{corners:?}");
    }
}

#[test]
fn corners_must_be_observed_inside_the_capture() {
    let source = from_luma(|x, y| {
        let left = 461. - f64::from(y) * 0.02;
        let right = 659. + f64::from(y) * 0.04;
        let bottom = 304. + (f64::from(x) - 460.) * 0.02;
        if f64::from(x) >= left && f64::from(x) < right && y >= 45 && f64::from(y) < bottom {
            73
        } else {
            41
        }
    })
    .unwrap();
    let clipped_height = 308;
    let shortened = ImageRaster::new(
        WIDTH,
        clipped_height,
        source.argb()[..(WIDTH * clipped_height) as usize].to_vec(),
    )
    .unwrap();
    let search = |image| {
        api::find_shop_frame(
            image,
            AnchorSettings::default(),
            &mut Detector,
            profile().unwrap(),
        )
        .unwrap()
    };
    assert!(search(&source).corners().is_some());
    assert!(search(&shortened).corners().is_none());
}

#[test]
fn the_same_outline_and_duplicate_titles_scale_together() {
    struct Scaled {
        factor: f64,
        shift: f64,
    }
    impl TextDetector for Scaled {
        fn read_tile(
            &mut self,
            _: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            for dx in [0., self.shift] {
                let corners = TITLE.map(|[x, y]| [(x + dx) * self.factor, y * self.factor]);
                lines.observe("SHOP INVENTORY", corners, Some(10. * self.factor))?;
            }
            Ok(())
        }
    }
    for scale in [1, 2] {
        let factor = f64::from(scale);
        let width = WIDTH * scale;
        let height = HEIGHT * scale;
        let pixels = (0..width * height)
            .map(|index| {
                let x = index % width / scale;
                let y = index / width / scale;
                if outline(x, y, 0) || outline(x, y, 1) {
                    0xffdd_dddd
                } else {
                    0xff33_3333
                }
            })
            .collect();
        let image = ImageRaster::new(width, height, pixels).unwrap();
        for shift in [0., 0.9] {
            let search = api::find_shop_frame(
                &image,
                AnchorSettings::default(),
                &mut Scaled { factor, shift },
                profile().unwrap(),
            )
            .unwrap();
            let expected = [[463., 46.], [662., 46.], [662., 305.], [463., 305.]];
            assert_eq!(
                search.corners(),
                Some(expected.map(|[x, y]| [x * factor, y * factor])),
                "{factor} {shift}"
            );
        }
    }
}
