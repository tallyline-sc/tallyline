// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validation of a supplied layout for a particular game version.

use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{GameVersion, UnpublishedVersion};
use tallyline_recognition::api::model::{
    Confidence, CorpusCapture, DecimalPrices, EvaluationError, FieldCounts, FrozenBaseline,
    LayoutTheme, LayoutVersions, Measurement, MeasurementMode, NumericProfile, ProfileKey,
    Verification, VersionFinding,
};
use tallyline_shared_kernel::api::model::{CaptureId, TradeSide, UexEnvironment};

pub(super) const LIVE: UexEnvironment = UexEnvironment::Live;

pub(super) fn key(theme: LayoutTheme) -> Option<ProfileKey> {
    layout(theme, DecimalPrices::WholeOnly, [1; 32])
}

fn numbers(prices: DecimalPrices) -> Option<NumericProfile> {
    NumericProfile::new(0.6, 0.3, 0.6, prices)
}

fn layout(theme: LayoutTheme, prices: DecimalPrices, digest: [u8; 32]) -> Option<ProfileKey> {
    Some(ProfileKey::new(
        super::profile()?,
        theme,
        numbers(prices)?,
        digest,
    ))
}

fn capture(
    id: u8,
    side: TradeSide,
    environment: UexEnvironment,
) -> Result<CorpusCapture<'static>, UnpublishedVersion> {
    Ok(CorpusCapture::new(
        CaptureId::from_sha256([id; 32]),
        environment,
        Some(GameVersion::new("Patch A")?),
        side,
        Verification::Verified,
    ))
}

pub(super) fn sample(
    id: u8,
    profile: ProfileKey,
    side: TradeSide,
) -> Result<Measurement<'static>, &'static str> {
    let source = capture(id, side, LIVE).map_err(|_| "invalid fixture version")?;
    let fields = FieldCounts::new(9, 10, 0).map_err(|_| "invalid fixture counts")?;
    Ok(source.measure(profile, MeasurementMode::Uncapped, Some(fields)))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_19_q_profile__verified_buy_and_sell_must_meet_the_frozen_field_ratio() {
    let history = GameVersionHistory::default();
    let profile = key(LayoutTheme::Blue).unwrap();
    let version = GameVersion::new("Patch A").unwrap();
    let buy = sample(1, profile, TradeSide::Buy).unwrap();
    let sell = sample(2, profile, TradeSide::Sell).unwrap();
    let baseline = FrozenBaseline::new(profile, 90, 100).unwrap();
    let measured = LayoutVersions::evaluate(baseline, &[buy, sell]).unwrap();
    let finding = measured.classify(LIVE, version, &history);
    assert_eq!(measured.profile(), profile);
    assert_eq!(finding, VersionFinding::Validated);
    assert!(!finding.requires_preview());
    assert_eq!(
        finding.cap(Confidence::new(0.95).unwrap()),
        Confidence::new(0.95).unwrap()
    );
    assert_eq!(
        measured.classify(UexEnvironment::Ptu, version, &history),
        VersionFinding::UnvalidatedGameVersion
    );
    let higher = FrozenBaseline::new(profile, 901, 1000).unwrap();
    for (baseline, samples) in [
        (higher, vec![buy, sell]),
        (baseline, vec![buy]),
        (baseline, vec![sell]),
    ] {
        let versions = LayoutVersions::evaluate(baseline, &samples).unwrap();
        assert_eq!(
            versions.classify(LIVE, version, &history),
            VersionFinding::UnvalidatedGameVersion
        );
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_19_q_profile__incomplete_capped_and_silently_wrong_runs_cannot_validate_a_version() {
    let history = GameVersionHistory::default();
    let profile = key(LayoutTheme::Blue).unwrap();
    let version = GameVersion::new("Patch A").unwrap();
    let baseline = FrozenBaseline::new(profile, 80, 100).unwrap();
    let buy = sample(1, profile, TradeSide::Buy).unwrap();
    let sell = sample(2, profile, TradeSide::Sell).unwrap();
    let extra = capture(3, TradeSide::Sell, LIVE).unwrap();
    for invalid in [
        extra.measure(
            profile,
            MeasurementMode::Capped,
            Some(FieldCounts::new(9, 10, 0).unwrap()),
        ),
        extra.measure(profile, MeasurementMode::Uncapped, None),
        extra.measure(
            profile,
            MeasurementMode::Uncapped,
            Some(FieldCounts::new(9, 10, 1).unwrap()),
        ),
    ] {
        let measured = LayoutVersions::evaluate(baseline, &[buy, sell, invalid]).unwrap();
        assert_eq!(
            measured.classify(LIVE, version, &history),
            VersionFinding::UnvalidatedGameVersion
        );
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_19_q_profile__only_matching_verified_versions_and_identical_profiles_combine() {
    let history = GameVersionHistory::default();
    let profile = key(LayoutTheme::Blue).unwrap();
    let version = GameVersion::new("Patch A").unwrap();
    let baseline = FrozenBaseline::new(profile, 9, 10).unwrap();
    let buy = sample(1, profile, TradeSide::Buy).unwrap();
    let sell = |label, verified| {
        CorpusCapture::new(
            CaptureId::from_sha256([2; 32]),
            LIVE,
            label,
            TradeSide::Sell,
            verified,
        )
        .measure(
            profile,
            MeasurementMode::Uncapped,
            Some(FieldCounts::new(9, 10, 0).unwrap()),
        )
    };
    let other = |profile| sample(2, profile, TradeSide::Sell).unwrap();
    let mut narrow = super::profile().unwrap();
    narrow.shop = super::ShopProfile::new([20., 14.], 80., [150., 260.], 0.1).unwrap();
    for unrelated in [
        other(layout(LayoutTheme::Blue, DecimalPrices::Allowed, [1; 32]).unwrap()),
        other(layout(LayoutTheme::Blue, DecimalPrices::WholeOnly, [2; 32]).unwrap()),
        other(key(LayoutTheme::GreyTeal).unwrap()),
        other(ProfileKey::new(
            narrow,
            LayoutTheme::Blue,
            numbers(DecimalPrices::WholeOnly).unwrap(),
            [1; 32],
        )),
        sell(Some(version), Verification::Unverified),
        sell(None, Verification::Verified),
        sell(
            Some(GameVersion::new("Other").unwrap()),
            Verification::Verified,
        ),
        capture(2, TradeSide::Sell, UexEnvironment::Ptu)
            .unwrap()
            .measure(
                profile,
                MeasurementMode::Uncapped,
                Some(FieldCounts::new(9, 10, 0).unwrap()),
            ),
    ] {
        let measured = LayoutVersions::evaluate(baseline, &[buy, unrelated]).unwrap();
        assert_eq!(
            measured.classify(LIVE, version, &history),
            VersionFinding::UnvalidatedGameVersion
        );
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_19_q_profile__a_capture_cannot_validate_both_sides_or_inflate_the_score() {
    let profile = key(LayoutTheme::Orange).unwrap();
    let baseline = FrozenBaseline::new(profile, 9, 10).unwrap();
    let buy = sample(1, profile, TradeSide::Buy).unwrap();
    let sell = sample(2, profile, TradeSide::Sell).unwrap();
    for duplicate in [
        buy,
        sample(1, profile, TradeSide::Sell).unwrap(),
        capture(1, TradeSide::Buy, UexEnvironment::Ptu)
            .unwrap()
            .measure(
                profile,
                MeasurementMode::Uncapped,
                Some(FieldCounts::new(9, 10, 0).unwrap()),
            ),
    ] {
        assert!(matches!(
            LayoutVersions::evaluate(baseline, &[buy, sell, duplicate]),
            Err(EvaluationError::DuplicateCapture)
        ));
    }
    let unverified = CorpusCapture::new(
        CaptureId::from_sha256([1; 32]),
        LIVE,
        Some(GameVersion::new("Patch A").unwrap()),
        TradeSide::Sell,
        Verification::Unverified,
    )
    .measure(profile, MeasurementMode::Capped, None);
    let versions = LayoutVersions::evaluate(baseline, &[buy, sell, unverified]).unwrap();
    assert_eq!(
        versions.classify(
            LIVE,
            GameVersion::new("Patch A").unwrap(),
            &GameVersionHistory::default()
        ),
        VersionFinding::Validated
    );
    assert!(FrozenBaseline::new(profile, 0, 0).is_err());
    assert!(FrozenBaseline::new(profile, 11, 10).is_err());
    assert!(FieldCounts::new(0, 0, 0).is_err());
    assert!(FieldCounts::new(u32::MAX, u32::MAX, 1).is_err());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_19_q_profile__ptu_uses_total_fields_and_exact_large_ratios() {
    let profile = key(LayoutTheme::Blue).unwrap();
    let ptu = UexEnvironment::Ptu;
    let version = GameVersion::new("Patch A").unwrap();
    let history = GameVersionHistory::default();
    let max = u32::MAX;
    let measured = |id, side, correct, total| {
        capture(id, side, ptu).unwrap().measure(
            profile,
            MeasurementMode::Uncapped,
            Some(FieldCounts::new(correct, total, 0).unwrap()),
        )
    };
    for (left, right, correct, total, expected) in [
        ((1, 2), (99, 99), 95, 100, VersionFinding::Validated),
        (
            (1, 1),
            (50, 100),
            70,
            100,
            VersionFinding::UnvalidatedGameVersion,
        ),
        (
            (max - 1, max),
            (max - 1, max),
            max - 1,
            max,
            VersionFinding::Validated,
        ),
        (
            (max - 1, max),
            (max - 2, max),
            max - 1,
            max,
            VersionFinding::UnvalidatedGameVersion,
        ),
    ] {
        let baseline = FrozenBaseline::new(profile, correct, total).unwrap();
        let data = [
            measured(1, TradeSide::Buy, left.0, left.1),
            measured(2, TradeSide::Sell, right.0, right.1),
        ];
        let versions = LayoutVersions::evaluate(baseline, &data).unwrap();
        assert_eq!(versions.classify(ptu, version, &history), expected);
        assert_eq!(
            versions.classify(LIVE, version, &history),
            VersionFinding::UnvalidatedGameVersion
        );
    }
}
