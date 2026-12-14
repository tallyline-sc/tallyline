// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Conflict decisions across capture orders and clock reliability.

use super::{FIRST, GOOD, SECOND, single_card};
use proptest::prelude::{TestCaseError, prop_assert_eq};
use proptest::test_runner::TestError;
use tallyline_game::api::model::CaptureInstant;
use tallyline_recognition::api;
use tallyline_recognition::api::model::{CardField, Confidence, FieldDecision, SendThreshold};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp};

#[test]
fn r_ocr_11_q_fields__uncertain_clocks_or_less_than_a_minute_require_selection_in_either_order() {
    let layout = single_card().unwrap();
    let clean = Confidence::new(0.95).unwrap();
    let instants = |time| {
        [
            CaptureInstant::Certain(time),
            CaptureInstant::Uncertain(time),
        ]
    };
    for (gap, long_enough) in [
        (0, false),
        (59_000, false),
        (59_999, false),
        (60_000, true),
        (61_000, true),
    ] {
        for first in instants(Timestamp::from_millis(501)) {
            for second in instants(Timestamp::from_millis(501 + gap)) {
                let left = layout.field_source(0, FIRST, first).unwrap();
                let right = layout.field_source(0, SECOND, second).unwrap();
                let old = CardField::new(left, GOOD, 657, clean);
                let new = CardField::new(right, GOOD, 659, clean);
                for input in [vec![old, new], vec![new, old]] {
                    let result = api::stitch_field(input, SendThreshold::default()).unwrap();
                    if long_enough
                        && matches!(
                            (first, second),
                            (CaptureInstant::Certain(_), CaptureInstant::Certain(_))
                        )
                    {
                        assert_eq!(result.proposal(), Some(new.value()));
                    } else {
                        assert_eq!(result.proposal(), None);
                        assert_eq!(result.decision(), FieldDecision::Ambiguous);
                        assert_eq!(result.confidence(), Confidence::new(0.60).unwrap());
                        assert_eq!(result.observations().len(), 2);
                    }
                }
            }
        }
    }
}

#[test]
fn r_ocr_11_q_fields__the_closest_differing_pair_decides_even_after_repeated_values()
-> Result<(), TestError<(u32, u32, bool)>> {
    let layout = single_card().unwrap();
    let clean = Confidence::new(0.95).unwrap();
    let source = |id, ms| {
        layout
            .field_source(
                0,
                CaptureId::from_sha256([id; 32]),
                CaptureInstant::Certain(Timestamp::from_millis(ms)),
            )
            .ok_or_else(|| TestCaseError::fail("missing source"))
    };
    crate::support::property_runner().run(
        &(0_u32..60_000, 0_u32..60_000, proptest::bool::ANY),
        |(first, last, conflict)| {
            let time = u64::from(first);
            let gap = if conflict { 59_999 } else { 60_000 };
            let a = CardField::new(source(4, 0)?, GOOD, 500, clean);
            let b = CardField::new(source(1, time)?, GOOD, 500, clean);
            let c = CardField::new(source(3, time + gap)?, GOOD, 540, clean);
            let d = CardField::new(source(2, time + gap + u64::from(last))?, GOOD, 540, clean);
            for input in [vec![a, b, c, d], vec![d, c, b, a], vec![c, a, d, b]] {
                let field = api::stitch_field(input, SendThreshold::default())
                    .map_err(|error| TestCaseError::fail(format!("{error:?}")))?;
                prop_assert_eq!(field.observations().len(), 4);
                prop_assert_eq!(field.proposal(), (!conflict).then_some(&540));
            }
            Ok(())
        },
    )
}
