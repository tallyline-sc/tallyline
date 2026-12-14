// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tone evidence from upright, privacy-filtered panels.

#[path = "panel_tone/tab_fill.rs"]
mod tab_fill;

use tallyline_recognition::api;
use tallyline_recognition::api::model::{
    GeometryProvenance, LowContrastCapture, PanelGeometry, PanelLimits, StrokeClipping,
    SuppliedPanels, ToneEvidence, ToneLimits, ToneProfile, ToneRegion,
};
use tallyline_shared_kernel::api::model::ImageRaster;

fn supplied() -> SuppliedPanels {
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

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels__each_panel_keeps_its_own_luma_percentiles_and_unstretched_pixels() {
    let grey = |code: u8| u32::from_be_bytes([255, code, code, code]);
    let mut pixels = vec![grey(255); 40 * 2];
    for y in 0..20 {
        for x in 0..40 {
            let code = match (x, y) {
                (0..=2, 0) => 0,
                (0..=1, 19) => 255,
                (0..=19, 0..=9) => 64,
                (0..=19, _) => 192,
                (_, 0..=9) => 0,
                _ => 75,
            };
            pixels.push(grey(code));
        }
    }
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let before = source.clone();
    let panels = api::prepare_panels(&source, &supplied(), PanelLimits::default()).unwrap();
    let shop = panels.shop().tone().unwrap();
    let location = panels.location().tone().unwrap();
    assert_eq!((shop.samples(), shop.black(), shop.white()), (400, 64, 192));
    assert_eq!(
        (location.samples(), location.black(), location.white()),
        (400, 0, 75)
    );
    assert_eq!(panels.shop().raster().argb()[3], grey(64));
    assert_eq!(panels.shop().raster().argb()[380], grey(255));
    assert_eq!(source, before);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels_r_cap_7__partly_masked_samples_have_no_vote() {
    let mut geometry = supplied();
    geometry.header = [[0., 0.], [40., 0.], [40., 2.25], [0., 2.25]];
    geometry.location.output = [1, 1];
    let mut pixels = vec![0xff40_4040; 40 * 22];
    for secret in [0xffff_00ff, 0xffff_ffff] {
        pixels[..120].fill(secret);
        let source = ImageRaster::new(40, 22, pixels.clone()).unwrap();
        let panels = api::prepare_panels(&source, &geometry, PanelLimits::default()).unwrap();
        let tone = panels.shop().tone().unwrap();
        assert_eq!((tone.samples(), tone.black(), tone.white()), (380, 64, 64));
        assert_eq!(panels.shop().raster().argb()[0], 0xff00_0000);
        assert_eq!(panels.location().tone(), None);
        assert_eq!(panels.location().raster().argb(), [0xff3d_3d3d]);
    }
    geometry.shop.output = [40, 40];
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&source, &geometry, PanelLimits::default()).unwrap();
    let tone = panels.shop().tone().unwrap();
    assert_eq!(
        (tone.samples(), tone.black(), tone.white()),
        (37 * 40, 64, 64)
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels__the_layout_stretch_clamps_outliers_and_abstains_for_flat_panels() {
    let grey = |code: u8| u32::from_be_bytes([255, code, code, code]);
    let mut pixels = vec![grey(50); 40 * 22];
    for y in 2..22 {
        pixels[y * 40 + 10..y * 40 + 20].fill(grey(150));
    }
    pixels[80..85].copy_from_slice(&[grey(0), grey(50), grey(100), grey(150), grey(255)]);
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&source, &supplied(), PanelLimits::default()).unwrap();
    let layout = panels.shop().normalised_luma().unwrap();
    assert_eq!(layout.len(), 400);
    assert_eq!(layout.take(5).collect::<Vec<_>>(), [0, 0, 128, 255, 255]);
    assert_eq!(&panels.shop().raster().argb()[..5], &source.argb()[80..85]);
    assert!(panels.location().normalised_luma().is_none());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels__rank_boundaries_use_rounded_luma_instead_of_the_brightest_channel() {
    let mut pixels = vec![0xffff_0000; 40 * 22];
    for y in 2..22 {
        pixels[y * 40 + 20..y * 40 + 40].fill(0xff00_ff00);
    }
    pixels[80..84].fill(0xff00_00ff);
    pixels[84..87].fill(0xffff_ffff);
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&source, &supplied(), PanelLimits::default()).unwrap();
    let shop = panels.shop().tone().unwrap();
    let location = panels.location().tone().unwrap();
    assert_eq!((shop.black(), shop.white()), (18, 255));
    assert_eq!((location.black(), location.white()), (182, 182));
    assert_eq!(panels.shop().normalised_luma().unwrap().nth(7), Some(39));
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels__fractional_ranks_round_up_after_mask_exclusion() {
    let mut geometry = supplied();
    geometry.header = [[0., 0.], [40., 0.], [40., 2.25], [0., 2.25]];
    let mut pixels = vec![0xff40_4040; 40 * 22];
    pixels[120..123].fill(0xff00_0000);
    pixels[123..125].fill(0xffff_ffff);
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&source, &geometry, PanelLimits::default()).unwrap();
    let tone = panels.shop().tone().unwrap();
    assert_eq!((tone.samples(), tone.black(), tone.white()), (380, 64, 255));
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels_r_cap_7__zero_weight_masked_neighbours_have_no_effect() {
    let mut geometry = supplied();
    geometry.header = [[0., 0.], [40., 0.], [40., 3.], [0., 1.5]];
    let source = ImageRaster::new(40, 22, vec![0xff40_4040; 40 * 22]).unwrap();
    let panels = api::prepare_panels(&source, &geometry, PanelLimits::default()).unwrap();
    assert_eq!(panels.shop().tone().unwrap().samples(), 393);
    assert_eq!(
        &panels.shop().raster().argb()[12..14],
        &[0xff40_4040, 0xff00_0000]
    );
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels__identical_panels_distinguish_saturated_strokes_from_bright_surroundings() {
    let mut pixels = vec![0xff80_4040; 40 * 22];
    pixels[80..86].copy_from_slice(&[
        0xffff_ffff,
        0xffff_0000,
        0xff00_ff00,
        0xff00_00ff,
        0xfffe_fefe,
        0xff00_0000,
    ]);
    let source = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&source, &supplied(), PanelLimits::default()).unwrap();
    let panel = panels.shop();
    let mut strokes = vec![false; 400];
    strokes[0..4].fill(true);
    let region = ToneRegion {
        columns: 0..20,
        rows: 0..20,
    };
    let bright = api::measure_tone(panel, &region, &strokes).unwrap();
    assert_eq!(bright.levels(), panel.tone().unwrap());
    assert_eq!(bright.median_saturation(), 128);
    assert_eq!(bright.stroke_count(), 4);
    assert_eq!(bright.saturated_strokes(), 4);
    strokes.rotate_right(4);
    let dim = api::measure_tone(panel, &region, &strokes).unwrap();
    assert_eq!(dim.levels(), bright.levels());
    assert_eq!(dim.median_saturation(), bright.median_saturation());
    assert_eq!(dim.stroke_count(), 4);
    assert_eq!(dim.saturated_strokes(), 0);
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_18_q_levels_r_cap_7__a_card_ignores_masked_samples_and_outside_pixels() {
    let mut geometry = supplied();
    geometry.header = [[0., 0.], [40., 0.], [40., 2.25], [0., 2.25]];
    let mut pixels = vec![0xffff_ffff; 40 * 22];
    pixels[123..127].copy_from_slice(&[0xff00_0000, 0xff00_00ff, 0xff40_4040, 0xffff_0000]);
    let image = ImageRaster::new(40, 22, pixels).unwrap();
    let panels = api::prepare_panels(&image, &geometry, PanelLimits::default()).unwrap();
    let region = ToneRegion {
        columns: 3..7,
        rows: 0..2,
    };
    let evidence = api::measure_tone(panels.shop(), &region, &[true; 8]).unwrap();
    assert_eq!(evidence.levels().samples(), 4);
    assert_eq!(evidence.levels().black(), 0);
    assert_eq!(evidence.levels().white(), 64);
    assert_eq!(evidence.median_saturation(), 0);
    assert_eq!(
        (evidence.saturated_strokes(), evidence.stroke_count()),
        (2, 4)
    );
    let masked = ToneRegion {
        columns: 3..7,
        rows: 0..1,
    };
    assert!(api::measure_tone(panels.shop(), &masked, &[true; 4]).is_none());
    let last = ToneRegion {
        columns: 19..20,
        rows: 19..20,
    };
    let white = api::measure_tone(panels.shop(), &last, &[false]).unwrap();
    assert_eq!(white.levels().white(), 255);
    assert_eq!(white.stroke_count(), 0);
}

#[test]
fn a_tone_measurement_requires_complete_in_bounds_rows_and_exact_stroke_coverage() {
    let image = ImageRaster::new(40, 22, vec![0xff40_4040; 40 * 22]).unwrap();
    let panels = api::prepare_panels(&image, &supplied(), PanelLimits::default()).unwrap();
    let panel = panels.location();
    for region in [
        ToneRegion {
            columns: 0..0,
            rows: 0..1,
        },
        ToneRegion {
            columns: 0..1,
            rows: 1..1,
        },
        ToneRegion {
            columns: 18..21,
            rows: 0..1,
        },
        ToneRegion {
            columns: 0..1,
            rows: 18..21,
        },
        ToneRegion {
            columns: 0..u32::MAX,
            rows: 0..u32::MAX,
        },
    ] {
        assert!(api::measure_tone(panel, &region, &[false; 3]).is_none());
    }
    let valid = ToneRegion {
        columns: 1..3,
        rows: 3..5,
    };
    assert!(api::measure_tone(panel, &valid, &[true; 3]).is_none());
    assert!(api::measure_tone(panel, &valid, &[true; 5]).is_none());
}

fn tone_sample(strokes: &[bool], body: u32, highlight: u32) -> Option<ToneEvidence> {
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

fn synthetic_reference() -> Option<(Vec<bool>, ToneEvidence)> {
    let mut strokes = vec![false; 400];
    strokes.get_mut(..80)?.fill(true);
    let reference = tone_sample(&strokes, 0xff80_2020, 0xffff_ffff)?;
    Some((strokes, reference))
}

fn synthetic_limits() -> ToneLimits {
    ToneLimits {
        raised_black: 65,
        compressed_range: 100,
        reduced_white: 180,
        saturation_retained_per_mille: 500,
        excess_clipping_per_mille: 150,
        minimum_strokes: 20,
    }
}

#[test]
fn a_white_glyph_core_only_signals_clipping_in_excess_of_the_sdr_reference() {
    let (mut strokes, reference) = synthetic_reference().unwrap();
    let profile = ToneProfile::from_reference(reference, synthetic_limits()).unwrap();
    let normal = profile.assess(reference);
    assert_eq!(normal.low_contrast(), None);
    assert_eq!(normal.clipping(), StrokeClipping::WithinLimit);
    assert_eq!(normal.cap_numeric_confidence(0.95), Some(0.95));
    assert!(!normal.requires_text_witness());

    strokes[50..80].fill(false);
    let clipped = tone_sample(&strokes, 0xff80_2020, 0xffff_ffff).unwrap();
    let result = profile.assess(clipped);
    assert_eq!(result.clipping(), StrokeClipping::ClippedHighlights);
    assert_eq!(result.low_contrast(), None);
    assert_eq!(result.cap_numeric_confidence(0.95), Some(0.75));
    assert_eq!(result.cap_numeric_confidence(0.30), Some(0.30));
    assert!(result.requires_text_witness());

    strokes[50] = true;
    let below = tone_sample(&strokes, 0xff80_2020, 0xffff_ffff).unwrap();
    assert_eq!(
        profile.assess(below).clipping(),
        StrokeClipping::WithinLimit
    );
}

#[test]
fn low_contrast_and_suspected_pq_require_distinct_evidence_and_never_raise_a_score() {
    let (strokes, reference) = synthetic_reference().unwrap();
    let profile = ToneProfile::from_reference(reference, synthetic_limits()).unwrap();
    for (background, white, expected) in [
        (
            0xff41_4141,
            0xffb4_b4b4,
            Some(LowContrastCapture::PqSuspected),
        ),
        (
            0xff41_4141,
            0xffb5_b5b5,
            Some(LowContrastCapture::LowContrast),
        ),
        (0xff40_4040, 0xffb4_b4b4, None),
        (
            0xff40_4040,
            0xffa4_a4a4,
            Some(LowContrastCapture::LowContrast),
        ),
        (0xff40_4040, 0xffa5_a5a5, None),
        (
            0xff80_4040,
            0xffa0_a0a0,
            Some(LowContrastCapture::LowContrast),
        ),
    ] {
        let observed = tone_sample(&strokes, background, white).unwrap();
        let finding = profile.assess(observed);
        assert_eq!(finding.low_contrast(), expected);
        assert_eq!(finding.clipping(), StrokeClipping::WithinLimit);
        assert_eq!(
            finding.requires_text_witness(),
            expected == Some(LowContrastCapture::PqSuspected)
        );
        assert_eq!(
            finding.cap_numeric_confidence(0.90),
            Some(if expected.is_some() { 0.75 } else { 0.90 })
        );
        assert_eq!(finding.cap_numeric_confidence(0.60), Some(0.60));
        for score in [f64::NAN, f64::INFINITY, -0.01, 1.01] {
            assert!(finding.cap_numeric_confidence(score).is_none());
        }
    }
}

#[test]
fn a_dim_card_can_also_have_clipped_highlights() {
    let (mut strokes, reference) = synthetic_reference().unwrap();
    let profile = ToneProfile::from_reference(reference, synthetic_limits()).unwrap();
    strokes[20..80].fill(false);
    let observed = tone_sample(&strokes, 0xff55_5555, 0xffff_ffff).unwrap();
    let result = profile.assess(observed);
    assert_eq!(result.low_contrast(), Some(LowContrastCapture::LowContrast));
    assert_eq!(result.clipping(), StrokeClipping::ClippedHighlights);
    assert!(result.requires_text_witness());
    assert_eq!(result.cap_numeric_confidence(1.0), Some(0.75));
}

#[test]
fn invalid_references_abstain_and_sparse_strokes_preserve_low_contrast() {
    let (mut strokes, reference) = synthetic_reference().unwrap();
    let limits = synthetic_limits();
    for invalid in [
        ToneLimits {
            minimum_strokes: 0,
            ..limits
        },
        ToneLimits {
            minimum_strokes: 81,
            ..limits
        },
        ToneLimits {
            raised_black: reference.levels().black(),
            ..limits
        },
        ToneLimits {
            reduced_white: limits.raised_black - 1,
            ..limits
        },
        ToneLimits {
            reduced_white: u8::MAX,
            ..limits
        },
        ToneLimits {
            compressed_range: u8::MAX,
            ..limits
        },
        ToneLimits {
            saturation_retained_per_mille: 1_000,
            ..limits
        },
        ToneLimits {
            excess_clipping_per_mille: 0,
            ..limits
        },
        ToneLimits {
            excess_clipping_per_mille: 751,
            ..limits
        },
        ToneLimits {
            excess_clipping_per_mille: 1_001,
            ..limits
        },
    ] {
        assert!(ToneProfile::from_reference(reference, invalid).is_none());
    }
    let grey = tone_sample(&strokes, 0xff20_2020, 0xffff_ffff).unwrap();
    assert!(ToneProfile::from_reference(grey, limits).is_none());
    let profile = ToneProfile::from_reference(reference, limits).unwrap();
    strokes[19..80].fill(false);
    let too_few = tone_sample(&strokes, 0xff80_2020, 0xffff_ffff).unwrap();
    let incomplete = profile.assess(too_few);
    assert_eq!(incomplete.clipping(), StrokeClipping::Unmeasured);
    assert!(incomplete.cap_numeric_confidence(0.9).is_none());
    assert!(incomplete.requires_text_witness());
    let dim = tone_sample(&strokes, 0xff41_4141, 0xffb4_b4b4).unwrap();
    let finding = profile.assess(dim);
    assert_eq!(finding.clipping(), StrokeClipping::Unmeasured);
    assert_eq!(
        finding.low_contrast(),
        Some(LowContrastCapture::PqSuspected)
    );
    assert!(finding.requires_text_witness());
    assert_eq!(finding.cap_numeric_confidence(0.90), Some(0.75));
}

#[test]
fn the_saturation_boundary_compares_exact_ratios_to_the_reference() {
    let mut strokes = vec![false; 400];
    strokes[..80].fill(true);
    let reference = tone_sample(&strokes, 0xfffa_3232, 0xffff_ffff).unwrap();
    assert_eq!(reference.median_saturation(), 204);
    let limits = ToneLimits {
        raised_black: 100,
        ..synthetic_limits()
    };
    let profile = ToneProfile::from_reference(reference, limits).unwrap();
    for (body, median, expected) in [
        (0xffaa_6666, 102, LowContrastCapture::PqSuspected),
        (0xffaa_6565, 104, LowContrastCapture::LowContrast),
    ] {
        let observed = tone_sample(&strokes, body, 0xffb4_b4b4).unwrap();
        assert_eq!(observed.median_saturation(), median);
        assert_eq!(profile.assess(observed).low_contrast(), Some(expected));
    }
}
