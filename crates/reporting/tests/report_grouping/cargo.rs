// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Size proposals joined to editable rows by group evidence and commodity identity.

use super::{capture, existing, shop, support};
use tallyline_game::api::model::{CaptureInstant, EnvironmentMapping};
use tallyline_recognition::api::StitchingService;
use tallyline_recognition::api::model::{
    CargoBoxes, CargoFinding, CargoObservation, Confidence, NameDecision, RawField, Scan,
    ScrollPage, ScrollThumb, SendThreshold,
};
use tallyline_reporting::api::model::{
    CargoRefusal, Deviation, Report, ReportId, ReportMembership, ReportState, ScanForGrouping,
    StockSettings,
};
use tallyline_reporting::api::{ManualReviewer, ReportGrouper};
use tallyline_shared_kernel::api::model::{
    CommodityId, ContainerSize, RowId, Timestamp, TradeSide, UexEnvironment,
};

const NOW: Timestamp = Timestamp::from_seconds(1_000);

#[test]
fn r_val_3_q_cargo__only_the_matching_editable_row_receives_a_proposal_and_a_deviation() {
    let key = support::key().unwrap();
    let mut draft = Report::manual(ReportId(7), key, NOW, None).unwrap();
    let other = draft.add_commodity(CommodityId(23)).unwrap();
    let gold = draft.add_commodity(CommodityId(42)).unwrap();
    let original = draft.clone();
    let instant = CaptureInstant::Certain(NOW);
    let source = ScanForGrouping::new(
        capture(3),
        Some(key.terminal()),
        Some(key.side()),
        key.environment(),
        instant,
    )
    .unwrap();
    let groups = ReportGrouper::default().group(vec![source]).unwrap();
    let membership = existing(7, &groups[0]).unwrap();
    let panel = shop::with_card(90.).unwrap();
    let names = [NameDecision::Unique(CommodityId(42))];
    let stitched = |id, time| {
        let page = ScrollPage::new(id, time, ScrollThumb::new(0, 60, 100));
        StitchingService::new(TradeSide::Buy)
            .stitch(&[Scan::new(page, &panel, &names).unwrap()])
            .unwrap()
    };
    let snapshot = support::snapshot(UexEnvironment::Live).unwrap();
    let reviewer = ManualReviewer::new(
        EnvironmentMapping::default(),
        StockSettings::default(),
        None,
    );
    let assessor = reviewer.deviations(key, &snapshot, NOW).unwrap();
    let page = stitched(source.capture(), instant);
    let review = assessor.cargo_review(&draft, membership, &page).unwrap();
    let threshold = SendThreshold::default();
    let raw = RawField::Read("8 16".to_owned());
    let result = review
        .row(gold, threshold, |origin| {
            assert_eq!(origin.capture(), source.capture());
            Some(CargoObservation::new(
                &raw,
                CargoBoxes::Count(2),
                Confidence::new(0.95).unwrap(),
            ))
        })
        .unwrap();
    assert_eq!(
        result.reading().eligible_sizes(),
        Some([ContainerSize::Scu8, ContainerSize::Scu16].as_slice())
    );
    assert_eq!(result.deviation().unwrap().row(), gold);
    assert_eq!(
        result.deviation().unwrap().deviation(),
        Deviation::NoReference
    );
    let count_mismatch = review
        .row(gold, threshold, |_| {
            Some(CargoObservation::new(
                &raw,
                CargoBoxes::Count(1),
                Confidence::new(0.95).unwrap(),
            ))
        })
        .unwrap();
    assert_eq!(
        count_mismatch.reading().findings()[0].1,
        CargoFinding::BoxCount(1)
    );
    assert!(count_mismatch.deviation().is_none());
    let mut lookups = 0;
    for id in [other, RowId(999)] {
        assert!(matches!(
            review.row(id, threshold, |_| {
                lookups += 1;
                None
            }),
            Err(CargoRefusal::NoMatchingRow)
        ));
    }
    assert_eq!(lookups, 0);
    for wrong in [
        stitched(capture(9), instant),
        stitched(capture(3), CaptureInstant::Uncertain(NOW)),
    ] {
        assert!(matches!(
            assessor.cargo_review(&draft, membership, &wrong),
            Err(CargoRefusal::WrongGroup)
        ));
    }
    let sent = ReportMembership::new(draft.id(), ReportState::Submitted, &groups[0]).unwrap();
    assert!(matches!(
        assessor.cargo_review(&draft, sent, &page),
        Err(CargoRefusal::NotDraft)
    ));
    let different = existing(8, &groups[0]).unwrap();
    assert!(matches!(
        assessor.cargo_review(&draft, different, &page),
        Err(CargoRefusal::WrongGroup)
    ));
    assert_eq!(draft, original);
}

#[test]
fn r_val_3_q_cargo__the_draft_can_predate_its_scans_but_cannot_claim_a_newer_observation() {
    let key = support::key().unwrap();
    let snapshot = support::snapshot(UexEnvironment::Live).unwrap();
    let reviewer = ManualReviewer::new(
        EnvironmentMapping::default(),
        StockSettings::default(),
        None,
    );
    let assessor = reviewer.deviations(key, &snapshot, NOW).unwrap();
    let shop = shop::expanded().unwrap();
    for instant in [CaptureInstant::Certain(NOW), CaptureInstant::Uncertain(NOW)] {
        let source = ScanForGrouping::new(
            capture(7),
            Some(key.terminal()),
            Some(key.side()),
            key.environment(),
            instant,
        )
        .unwrap();
        let groups = ReportGrouper::default().group(vec![source]).unwrap();
        let membership = existing(7, &groups[0]).unwrap();
        let page = ScrollPage::new(source.capture(), instant, ScrollThumb::new(0, 100, 100));
        let stitched = StitchingService::new(TradeSide::Buy)
            .stitch(&[Scan::new(page, &shop, &[]).unwrap()])
            .unwrap();
        let draft =
            |time| Report::manual(ReportId(7), key, Timestamp::from_seconds(time), None).unwrap();
        assert!(
            assessor
                .cargo_review(&draft(999), membership, &stitched)
                .is_ok()
        );
        assert!(matches!(
            assessor.cargo_review(&draft(1001), membership, &stitched),
            Err(CargoRefusal::WrongGroup)
        ));
    }
}
