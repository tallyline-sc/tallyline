// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automatic screening at the decoded image boundary.

use tallyline_recognition::api::model::{
    AnchorLines, AnchorReadError, AnchorSettings, LocationProfile, TerminalProfile,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::{ImageRaster, InvalidRaster};

use super::Titles;

type Quad = [[f64; 2]; 4];
const HEADER: Quad = [[75., 20.], [175., 20.], [175., 40.], [75., 40.]];

struct Headings<'a>(&'a [Quad]);

impl TextDetector for Headings<'_> {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        Titles { calls: 0 }.read_tile(tile, lines)?;
        for &corners in self.0 {
            lines.observe("COMMODITIES", corners, None)?;
        }
        Ok(())
    }
}

fn screen(
    detector: &mut dyn TextDetector,
    layouts: &[TerminalProfile],
) -> Result<Option<ImageRaster>, InvalidRaster> {
    Ok(api::screen_clipboard_image(
        super::capture()?,
        AnchorSettings::default(),
        detector,
        layouts,
    ))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_16_q_screening__only_a_measured_terminal_returns_the_original_image() {
    let layout = super::profile().expect("paired layout");
    let source = super::capture().expect("paired panels with no inventory selected");
    let accepted = api::screen_clipboard_image(
        source,
        AnchorSettings::default(),
        &mut Headings(&[HEADER]),
        &[layout],
    )
    .expect("an unselected inventory needs no cargo row");
    assert_eq!(accepted, super::capture().expect("unchanged capture"));
    assert_eq!(
        screen(&mut Headings(&[HEADER]), &[layout, layout]),
        Ok(None)
    );
}

#[test]
fn the_header_must_be_unambiguous_above_the_inventory_on_the_left() {
    let layout = super::profile().expect("paired layout");
    let remote = HEADER.map(|[x, y]| [x + 385., y]);
    let left_touch = [[10., 20.], [60., 20.], [60., 40.], [10., 40.]];
    let right_touch = HEADER.map(|[x, y]| [x + 65., y]);
    let skewed = [[65., 20.], [90., 20.], [140., 40.], [115., 40.]];
    let conflict = HEADER.map(|[x, y]| [x + 10., y]);
    let touching = HEADER.map(|[x, y]| [x, y + 15.]);
    for headers in [
        &[][..],
        &[remote],
        &[left_touch],
        &[right_touch],
        &[skewed],
        &[touching],
        &[HEADER, conflict],
        &[conflict, HEADER],
    ] {
        assert_eq!(
            screen(&mut Headings(headers), &[layout]),
            Ok(None),
            "{headers:?}"
        );
    }
    assert!(matches!(
        screen(&mut Headings(&[HEADER, HEADER]), &[layout]),
        Ok(Some(_))
    ));
}

#[test]
fn invisible_pixels_cannot_supply_a_terminal_or_reach_the_detector() {
    let source = super::capture().expect("paired panels");
    let layout = super::profile().expect("paired layout");
    for alpha in [0, 254_u32] {
        let mut pixels = source.argb().to_vec();
        let last = pixels.last_mut().expect("nonempty capture");
        *last = (*last & 0x00ff_ffff) | (alpha << 24);
        let hidden = ImageRaster::new(source.width(), source.height(), pixels).expect("same size");
        let mut titles = Titles { calls: 0 };
        assert_eq!(
            api::screen_clipboard_image(hidden, AnchorSettings::default(), &mut titles, &[layout]),
            None
        );
        assert_eq!(titles.calls, 0);
    }
}

#[test]
fn the_automatic_path_discards_estimates_that_manual_review_can_show() {
    let layout = TerminalProfile {
        location: LocationProfile::new([5., 16.], 80., [150., 24.], 0.1).expect("shorter field"),
        ..super::profile().expect("paired layout")
    };
    let source = super::capture().expect("paired panels");
    let mut detector = Headings(&[HEADER]);
    let manual =
        api::match_terminal_profiles(&source, AnchorSettings::default(), &mut detector, &[layout])
            .expect("complete search");
    assert!(manual.for_review().is_some());
    assert_eq!(screen(&mut detector, &[layout]), Ok(None));
}

#[test]
fn a_late_detector_failure_or_line_limit_discards_the_whole_image() {
    struct Interrupted(AnchorReadError);

    impl TextDetector for Interrupted {
        fn read_tile(
            &mut self,
            tile: &ImageRaster,
            lines: &mut AnchorLines<'_>,
        ) -> Result<(), AnchorReadError> {
            Headings(&[HEADER]).read_tile(tile, lines)?;
            if self.0 == AnchorReadError::Limit {
                lines.observe(&"a".repeat(4_097), HEADER, None)?;
                return Ok(());
            }
            Err(self.0)
        }
    }

    let layout = super::profile().expect("paired layout");
    for error in [AnchorReadError::Detector, AnchorReadError::Limit] {
        assert_eq!(screen(&mut Interrupted(error), &[layout]), Ok(None));
    }
}
