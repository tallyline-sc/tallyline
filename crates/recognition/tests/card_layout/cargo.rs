// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional size evidence from complete cards at a selected terminal.

use super::super::catalogue::cached;
use super::super::location;
use super::{one_card, page, panels, reader};
use std::num::NonZeroU32;
use tallyline_recognition::api::model::{
    CargoBoxes, CargoFinding, CargoObservation, CommodityRow, Confidence, FieldDecision,
    NameDecision, RawField, Scan, SendThreshold,
};
use tallyline_recognition::api::{CargoCheck, StitchingService};
use tallyline_reference_data::api::model::{EndpointData, ReferenceSnapshot, UexEnvironment};
use tallyline_shared_kernel::api::model::{CommodityId, ContainerSize, TerminalId, TradeSide};

const LIVE: UexEnvironment = UexEnvironment::Live;
const TERMINAL: TerminalId = TerminalId(11);

fn snapshot(limit: u32) -> ReferenceSnapshot {
    let terminal =
        location::kiosk(TERMINAL.0, "Desk").with_max_container_size(NonZeroU32::new(limit));
    cached(LIVE, [EndpointData::Terminals(vec![terminal])])
}

fn with_row(inspect: impl FnOnce(&CommodityRow<'_>)) -> Result<(), String> {
    let panels = panels().map_err(|error| format!("{error:?}"))?;
    let layout = one_card(&panels).map_err(|error| format!("{error:?}"))?;
    let shop =
        reader(&layout, &panels)(&[("IN DEMAND x", 40.)]).map_err(|error| format!("{error:?}"))?;
    let names = [NameDecision::Unique(CommodityId(42))];
    let scan = Scan::new(page(1, 0, 100), &shop, &names).map_err(|error| format!("{error:?}"))?;
    let group = StitchingService::new(TradeSide::Sell)
        .stitch(&[scan])
        .map_err(|error| format!("{error:?}"))?;
    let [row] = group.rows() else {
        return Err("expected one complete card".to_owned());
    };
    inspect(row);
    Ok(())
}

#[test]
fn r_val_3_q_cargo__a_gap_is_reviewable_without_filling_it_or_passing_it_on() {
    let catalogue = snapshot(32);
    let check = CargoCheck::for_terminal(&catalogue, LIVE, TERMINAL).unwrap();
    with_row(|row| {
        let raw = RawField::Read("1,4,8".to_owned());
        let result = check
            .assess(row, SendThreshold::default(), |_| {
                Some(CargoObservation::new(
                    &raw,
                    CargoBoxes::Count(3),
                    Confidence::new(0.95).unwrap(),
                ))
            })
            .unwrap();
        let field = result.field().unwrap();
        assert_eq!(
            field.proposal().unwrap(),
            &[
                ContainerSize::Scu1,
                ContainerSize::Scu4,
                ContainerSize::Scu8
            ]
        );
        assert_eq!(field.confidence(), Confidence::new(0.75).unwrap());
        assert_eq!(
            result.findings(),
            &[(row.sources()[0], CargoFinding::NonContiguous)]
        );
        assert_eq!(result.eligible_sizes(), None);
    })
    .unwrap();
}

#[test]
fn r_val_3_q_cargo__all_28_runs_include_singletons_and_the_step_through_24() {
    let catalogue = snapshot(0);
    let check = CargoCheck::for_terminal(&catalogue, LIVE, TERMINAL).unwrap();
    let vocabulary = ["1", "2", "4", "8", "16", "24", "32"];
    with_row(|row| {
        for length in 1..=vocabulary.len() {
            for run in vocabulary.windows(length) {
                for separator in [", ", " "] {
                    let raw = RawField::Read(run.join(separator));
                    let score = Confidence::new(0.80).unwrap();
                    let result = check
                        .assess(row, SendThreshold::default(), |_| {
                            Some(CargoObservation::new(
                                &raw,
                                CargoBoxes::Count(length),
                                score,
                            ))
                        })
                        .unwrap();
                    assert!(result.findings().is_empty(), "{raw:?}");
                    assert_eq!(result.field().unwrap().confidence(), score);
                    let actual: Vec<_> = result
                        .eligible_sizes()
                        .unwrap()
                        .iter()
                        .map(|size| size.scu().to_string())
                        .collect();
                    assert_eq!(actual, run);
                }
            }
        }
    })
    .unwrap();
}

#[test]
fn r_val_3_q_cargo__absence_differs_from_an_unreadable_or_malformed_list() {
    let catalogue = snapshot(0);
    let check = CargoCheck::for_terminal(&catalogue, LIVE, TERMINAL).unwrap();
    with_row(|row| {
        let absent = check
            .assess(row, SendThreshold::default(), |_| None)
            .unwrap();
        assert_eq!(absent.eligible_sizes(), None);
        assert!(absent.findings().is_empty());
        assert_eq!(absent.confidence(), None);
        let invalid = [
            "",
            " ",
            "01",
            "１",
            "1,",
            ",2",
            "1,,2",
            "2 4,8",
            "4 SCU",
            "12",
            "3",
            "I",
            "1,2,4,8,16,24,32,1",
        ];
        let inputs = invalid
            .into_iter()
            .map(|text| RawField::Read(text.to_owned()))
            .chain([RawField::Unreadable, RawField::Read(format!("1{:512}", ""))]);
        for raw in inputs {
            for score in [0.20_f64, 0.96] {
                let result = check
                    .assess(row, SendThreshold::default(), |_| {
                        Some(CargoObservation::new(
                            &raw,
                            CargoBoxes::Count(1),
                            Confidence::new(score).unwrap(),
                        ))
                    })
                    .unwrap();
                assert_eq!(
                    result.findings(),
                    &[(row.sources()[0], CargoFinding::Unreadable)],
                    "{raw:?}"
                );
                assert!(result.field().is_none());
                assert_eq!(result.confidence(), Confidence::new(score.min(0.30)));
                assert_eq!(result.eligible_sizes(), None);
            }
        }
    })
    .unwrap();
}

#[test]
fn r_val_3_q_cargo__count_order_and_terminal_checks_are_independent_and_never_raise_a_score() {
    let catalogue = snapshot(16);
    assert!(CargoCheck::for_terminal(&catalogue, UexEnvironment::Ptu, TERMINAL).is_none());
    assert!(CargoCheck::for_terminal(&catalogue, LIVE, TerminalId(10)).is_none());
    let check = CargoCheck::for_terminal(&catalogue, LIVE, TERMINAL).unwrap();
    with_row(|row| {
        let source = row.sources()[0];
        let limit = CargoFinding::TerminalLimit(NonZeroU32::new(16).unwrap());
        for (text, boxes, reasons) in [
            ("8,16", 0, vec![CargoFinding::BoxCount(0)]),
            ("8,16", 3, vec![CargoFinding::BoxCount(3)]),
            ("16,24", 2, vec![limit]),
            ("16,16", 2, vec![CargoFinding::NonContiguous]),
            (
                "32,8",
                1,
                vec![
                    CargoFinding::NonContiguous,
                    CargoFinding::BoxCount(1),
                    limit,
                ],
            ),
        ] {
            let raw = RawField::Read(text.to_owned());
            let expected: Vec<_> = reasons.into_iter().map(|reason| (source, reason)).collect();
            for score in [0.20_f64, 0.96] {
                let result = check
                    .assess(row, SendThreshold::default(), |_| {
                        Some(CargoObservation::new(
                            &raw,
                            CargoBoxes::Count(boxes),
                            Confidence::new(score).unwrap(),
                        ))
                    })
                    .unwrap();
                assert_eq!(result.findings(), expected);
                assert_eq!(result.confidence(), Confidence::new(score.min(0.75)));
                assert_eq!(result.eligible_sizes(), None);
            }
        }
        let raw = RawField::Read("8,16".to_owned());
        let threshold = SendThreshold::new(0.96).unwrap();
        let result = check
            .assess(row, threshold, |_| {
                Some(CargoObservation::new(
                    &raw,
                    CargoBoxes::Count(2),
                    Confidence::new(0.95).unwrap(),
                ))
            })
            .unwrap();
        assert!(result.findings().is_empty());
        assert_eq!(result.eligible_sizes(), None);
    })
    .unwrap();
}

#[test]
fn r_val_3_q_cargo__two_captures_preserve_disagreement_and_a_bad_reading_cannot_disappear() {
    let catalogue = snapshot(32);
    let check = CargoCheck::for_terminal(&catalogue, LIVE, TERMINAL).unwrap();
    let panels = panels().unwrap();
    let layout = one_card(&panels).unwrap();
    let shop = reader(&layout, &panels)(&[("IN STOCK x", 40.)]).unwrap();
    let names = [NameDecision::Unique(CommodityId(42))];
    let top = page(1, 0, 50);
    let bottom = page(2, 50, 100);
    let scans = [bottom, top].map(|page| Scan::new(page, &shop, &names).unwrap());
    let group = StitchingService::new(TradeSide::Buy)
        .stitch(&scans)
        .unwrap();
    let row = &group.rows()[0];
    let first = RawField::Read("8 16".to_owned());
    let compare = |second: &RawField<String>| {
        check
            .assess(row, SendThreshold::default(), |source| {
                let text = if source.capture() == top.capture() {
                    &first
                } else {
                    second
                };
                Some(CargoObservation::new(
                    text,
                    CargoBoxes::Count(2),
                    Confidence::new(0.95).unwrap(),
                ))
            })
            .unwrap()
    };
    let conflict = compare(&RawField::Read("16,24".to_owned()));
    let field = conflict.field().unwrap();
    assert_eq!(field.decision(), FieldDecision::Ambiguous);
    assert_eq!(field.observations().len(), 2);
    assert_eq!(conflict.eligible_sizes(), None);
    assert_eq!(conflict.confidence(), Confidence::new(0.60));
    let unreadable = compare(&RawField::Unreadable);
    assert_eq!(unreadable.confidence(), Confidence::new(0.30));
    assert_eq!(unreadable.eligible_sizes(), None);
    assert_eq!(
        unreadable.findings(),
        &[(row.sources()[1], CargoFinding::Unreadable)]
    );
    assert_eq!(
        unreadable.field().unwrap().observations()[0].source(),
        row.sources()[0]
    );
    let consistent = compare(&RawField::Read("8,16".to_owned()));
    assert_eq!(
        consistent.eligible_sizes(),
        Some([ContainerSize::Scu8, ContainerSize::Scu16].as_slice())
    );
}

#[test]
fn r_ocr_9_q_boxes__uncertain_outlines_withhold_the_original_legible_sizes() {
    let catalogue = snapshot(32);
    let check = CargoCheck::for_terminal(&catalogue, LIVE, TERMINAL).unwrap();
    with_row(|row| {
        let raw = RawField::Read("8 16".to_owned());
        let panels = panels().unwrap();
        let layout = one_card(&panels).unwrap();
        let counts = layout.cargo_boxes(&panels).unwrap();
        let result = check
            .assess(row, SendThreshold::default(), |source| {
                let &(_, boxes) = counts
                    .iter()
                    .find(|(index, _)| *index == source.card_index())?;
                Some(CargoObservation::new(
                    &raw,
                    boxes,
                    Confidence::new(0.95).unwrap(),
                ))
            })
            .unwrap();
        assert_eq!(counts, [(0, CargoBoxes::Uncertain)]);
        assert_eq!(
            result.field().unwrap().proposal().unwrap(),
            &[ContainerSize::Scu8, ContainerSize::Scu16]
        );
        assert_eq!(result.confidence(), Confidence::new(0.60));
        assert_eq!(
            result.findings(),
            &[(row.sources()[0], CargoFinding::UncertainBoxes)]
        );
        assert_eq!(result.eligible_sizes(), None);
    })
    .unwrap();
}
