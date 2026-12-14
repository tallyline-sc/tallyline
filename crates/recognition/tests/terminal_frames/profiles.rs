// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Measured panel matching against multiple supplied layouts.

use tallyline_recognition::api::model::{
    AnchorLines, AnchorReadError, AnchorSettings, EstimatedPanels, LocateMiss, LocationProfile,
    PanelLimits, ProfileMiss, ShopProfile, TerminalProfile,
};
use tallyline_recognition::api::{self, TextDetector};
use tallyline_shared_kernel::api::model::{ImageRaster, InvalidRaster};

fn coloured_capture(right: u32, foreground: u32) -> Result<ImageRaster, InvalidRaster> {
    let source = super::capture()?;
    let pixels = source
        .argb()
        .iter()
        .enumerate()
        .map(|(index, &pixel)| {
            let x = index % super::WIDTH as usize;
            if pixel != 0xff88_8888 {
                pixel
            } else if x < right as usize {
                foreground
            } else {
                0xff44_4444
            }
        })
        .collect();
    ImageRaster::new(super::WIDTH, super::HEIGHT, pixels)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_3__paired_frame_evidence_selects_by_geometry_across_colours_in_one_pass() {
    let wide = super::profile().expect("valid wide layout");
    let narrow = TerminalProfile {
        shop: ShopProfile::new([20., 14.], 80., [150., 260.], 0.1).expect("valid narrow panel"),
        location: wide.location,
    };
    for colour in [0xffff_7500, 0xff43_8fff, 0xff42_c4b4, 0xff85_1414] {
        for (right, expected) in [(662, wide), (612, narrow)] {
            let capture = coloured_capture(right, colour).expect("valid raster");
            for layouts in [[wide, narrow], [narrow, wide]] {
                let mut titles = super::Titles { calls: 0 };
                let result = api::match_terminal_profiles(
                    &capture,
                    AnchorSettings::default(),
                    &mut titles,
                    &layouts,
                )
                .expect("complete title search");
                assert_eq!(titles.calls, 1);
                assert_eq!(result.miss(), None);
                assert_eq!(result.evidence().anchors().len(), 2);
                let found = result.measured().expect("unique measured pair");
                assert_eq!(found.profile(), expected);
                assert_eq!(found.location(), Some(super::SELECTOR));
                assert_eq!(
                    found.shop().expect("measured shop")[1],
                    [f64::from(right), 45.]
                );
                assert!(found.profile_preview().is_none());
            }
        }
    }
}

#[test]
fn equally_plausible_measured_layouts_leave_the_choice_open_in_either_order() {
    let source = super::capture().expect("paired panels");
    let wide = super::profile().expect("valid wide layout");
    let alternative = TerminalProfile {
        shop: ShopProfile::new([20., 14.], 80., [200., 260.], 0.08).expect("tighter layout"),
        location: wide.location,
    };
    for layouts in [[wide, alternative], [alternative, wide]] {
        let mut titles = super::Titles { calls: 0 };
        let result =
            api::match_terminal_profiles(&source, AnchorSettings::default(), &mut titles, &layouts)
                .expect("complete title search");
        assert_eq!(result.miss(), Some(ProfileMiss::Ambiguous));
        assert!(result.measured().is_none());
        assert_eq!(titles.calls, 1);
    }
}

#[test]
fn separate_partial_matches_do_not_supply_a_pair_or_hide_recovery_evidence() {
    let source = super::capture().expect("paired panels");
    let wide = super::profile().expect("valid wide layout");
    let shop_only = TerminalProfile {
        location: LocationProfile::new([5., 16.], 80., [150., 24.], 0.1).expect("shorter field"),
        ..wide
    };
    let location_only = TerminalProfile {
        shop: ShopProfile::new([20., 14.], 80., [150., 260.], 0.1).expect("narrower panel"),
        ..wide
    };
    for profiles in [[shop_only, location_only], [location_only, shop_only]] {
        let mut titles = super::Titles { calls: 0 };
        let result = api::match_terminal_profiles(
            &source,
            AnchorSettings::default(),
            &mut titles,
            &profiles,
        )
        .expect("complete title search");
        assert_eq!(result.miss(), Some(ProfileMiss::Ambiguous));
        assert!(result.for_review().is_none());
        assert_eq!(result.evidence().anchors().len(), 2);
        assert!(result.measured().is_none());
        assert_eq!(titles.calls, 1);
    }
}

#[test]
fn one_inferred_field_preserves_the_measured_shop_and_privacy_gate() {
    let source = super::capture().expect("paired panels");
    let profile = TerminalProfile {
        location: LocationProfile::new([5., 16.], 80., [150., 24.], 0.1).expect("shorter field"),
        ..super::profile().expect("valid wide layout")
    };
    let choice = api::match_terminal_profiles(
        &source,
        AnchorSettings::default(),
        &mut super::Titles { calls: 0 },
        &[profile],
    )
    .expect("complete title search");
    assert!(choice.measured().is_none());
    let review = choice.for_review().expect("one projected pair");
    assert_eq!(review.shop(), Some(super::SHOP));
    assert_eq!(review.location(), None);
    let panels = review
        .prepare_preview([200, 260], [150, 24], PanelLimits::default())
        .expect("projected selector clears the header");
    assert_eq!(panels.provenance(), Some(EstimatedPanels::Location));
    assert!(panels.requires_privacy_confirmation());
}

#[test]
fn invalid_profile_counts_stop_before_any_detector_call() {
    let source = super::capture().expect("paired panels");
    let layouts = [super::profile().expect("valid layout"); 9];
    let mut titles = super::Titles { calls: 0 };
    for profiles in [&layouts[..0], &layouts[..]] {
        assert!(matches!(
            api::match_terminal_profiles(&source, AnchorSettings::default(), &mut titles, profiles),
            Err(AnchorReadError::ProfileCount)
        ));
    }
    assert_eq!(titles.calls, 0);
    let at_limit = api::match_terminal_profiles(
        &source,
        AnchorSettings::default(),
        &mut titles,
        &layouts[..8],
    )
    .expect("maximum profile count");
    assert_eq!(at_limit.miss(), Some(ProfileMiss::Ambiguous));
    assert_eq!(titles.calls, 1);
}

struct Retry {
    final_pass: Result<LocateMiss, AnchorReadError>,
    calls: usize,
}

impl TextDetector for Retry {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        self.calls += 1;
        if tile.height() != super::HEIGHT {
            lines.observe(
                "SHOP INVENTORY",
                super::SHOP_TITLE.map(|[x, y]| [x / 2., y / 2.]),
                Some(5.),
            )?;
            return lines.observe(
                "YOUR INVENTORIES",
                super::LEFT_TITLE.map(|[x, y]| [x / 2., y / 2.]),
                Some(5.),
            );
        }
        match self.final_pass? {
            LocateMiss::WrongScreen => Ok(()),
            LocateMiss::NotLocated => lines.observe("SHOP INVENTORY", super::SHOP_TITLE, Some(10.)),
            LocateMiss::LayoutLabelsNotRecognised => {
                lines.observe("¤17/SCU", super::SHOP_TITLE, None)?;
                lines.observe("¤23/SCU", super::LEFT_TITLE, None)
            }
        }
    }
}

#[test]
fn the_final_pass_alone_supplies_recovery_clues_for_every_profile() {
    let image = super::capture().expect("paired panels");
    let settings = AnchorSettings::new(super::HEIGHT / 2, 2048, 8).expect("half-scale first pass");
    let layouts = [super::profile().expect("valid layout"); 2];
    for final_pass in [
        Ok(LocateMiss::WrongScreen),
        Ok(LocateMiss::NotLocated),
        Ok(LocateMiss::LayoutLabelsNotRecognised),
        Err(AnchorReadError::Detector),
    ] {
        let mut detector = Retry {
            final_pass,
            calls: 0,
        };
        let result = api::match_terminal_profiles(&image, settings, &mut detector, &layouts);
        assert_eq!(detector.calls, 2);
        assert_eq!(
            result.map(|choice| {
                assert!(choice.for_review().is_none());
                choice.miss()
            }),
            final_pass.map(|reason| Some(ProfileMiss::Unmatched(reason)))
        );
    }
}
