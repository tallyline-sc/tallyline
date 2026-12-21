// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! OCR price evidence and the working value under a single average-price policy.

use super::{support, tone};
use tallyline_game::api::model::GameEnvironment;
use tallyline_recognition::api::PriceCandidateEvaluator;
use tallyline_recognition::api::model::{
    DecimalPrices, DigitEvidence, PriceBasis, PriceMatch, PriceObservation, SendThreshold, TextSize,
};
use tallyline_reference_data::api::model::{
    Commodity, CommodityAverages, EndpointData, PriceReferenceSource, UexEnvironment,
};
use tallyline_reporting::api::ManualReviewer;
use tallyline_reporting::api::model::{Deviation, ReportKey, StockSettings};
use tallyline_shared_kernel::api::model::{CommodityId, Percent, Timestamp, TradeSide};

const GOLD: CommodityId = CommodityId(42);

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(super) fn check_bands() -> Result<()> {
    for (percent, within, outside) in [(25, "4050", "4051"), (2, "2808", "2809")] {
        let policy = Policy::new(GameEnvironment::Live, Some("2700"), percent)?;
        policy.check_boundary(within, PriceMatch::WithinTolerance, Deviation::NoReference)?;
        policy.check_boundary(outside, PriceMatch::OutOfTolerance, Deviation::Major)?;
    }
    let live = GameEnvironment::Live;
    Policy::new(live, Some("2700"), 2)?.check_uncertain(Some("2610"))?;
    for (channel, average) in [
        (live, None),
        (live, Some("0")),
        (GameEnvironment::Ptu, Some("2700")),
    ] {
        Policy::new(channel, average, 2)?.check_uncertain(None)?;
    }
    Ok(())
}

struct Policy {
    key: ReportKey,
    snapshot: tallyline_reference_data::api::model::ReferenceSnapshot,
    reviewer: ManualReviewer,
    tolerance: Percent,
}

impl Policy {
    fn new(channel: GameEnvironment, average: Option<&str>, percent: u32) -> Result<Self> {
        let tolerance = Percent::whole(percent);
        let reviewer = ManualReviewer::new(
            Default::default(),
            StockSettings::default(),
            Some(tolerance),
        );
        let terminal = support::key()?.terminal();
        let key = ReportKey::new(terminal, TradeSide::Buy, channel)?;
        let catalogue = support::snapshot(UexEnvironment::Live)?;
        let depot = catalogue.terminal(terminal).ok_or("missing terminal")?;
        let commodity = Commodity::new(
            GOLD,
            "Gold",
            "GOLD",
            true,
            CommodityAverages::new(average.map(str::parse).transpose()?, Some("2010".parse()?)),
        );
        let snapshot = support::catalogue::cached_snapshot(
            reviewer.environment_for(channel),
            vec![
                EndpointData::Terminals(vec![depot.clone()]),
                EndpointData::Commodities(vec![commodity]),
            ],
        );
        Ok(Self {
            key,
            snapshot,
            reviewer,
            tolerance,
        })
    }

    fn evaluate(
        &self,
        token: &str,
        second: f32,
    ) -> Result<tallyline_recognition::api::model::PriceProposal> {
        let mut digits = [DigitEvidence::new(1.0).ok_or("strong digit")?; 4];
        digits[1] = DigitEvidence::new(second).ok_or("second digit")?;
        let (_, profile, reference) = tone::reference_profile().ok_or("tone reference")?;
        let evaluator = PriceCandidateEvaluator::new(
            &self.snapshot,
            self.snapshot.environment(),
            self.key.terminal(),
            self.key.side(),
        )
        .with_price_tolerance(self.tolerance);
        let decision = evaluator.evaluate(
            GOLD,
            PriceObservation {
                tone: profile.assess(reference),
                token,
                digits: &digits,
                decimals: DecimalPrices::WholeOnly,
                geometry: None,
                size: TextSize::Normal,
            },
        );
        decision
            .proposal()
            .ok_or_else(|| format!("{decision:?}").into())
    }

    fn assessment(&self) -> Result<tallyline_reporting::api::DeviationAssessor<'_>> {
        Ok(self
            .reviewer
            .deviations(self.key, &self.snapshot, Timestamp::from_seconds(1000))?)
    }

    fn check_boundary(
        &self,
        price: &str,
        comparison: PriceMatch,
        severity: Deviation,
    ) -> Result<()> {
        let proposal = self.evaluate(&format!("{price}/SCU"), 1.0)?;
        assert_eq!(proposal.comparison(), comparison);
        assert_eq!(proposal.value(), price.parse()?);
        let assessed = self.assessment()?.observed_price(GOLD, proposal.value());
        assert_eq!(assessed.deviation(), Some(severity));
        assert_eq!(
            assessed.reference_source(),
            Some(PriceReferenceSource::CommodityAverage)
        );
        assert_eq!(assessed.reference_source(), proposal.reference());
        assert_eq!(assessed.reference_age_millis(), None);
        assert_eq!(assessed.reference(), Some("2700".parse()?));
        Ok(())
    }

    fn check_uncertain(&self, repair: Option<&str>) -> Result<()> {
        let proposal = self.evaluate("2,010/SCU", 0.61)?;
        assert!(!proposal.eligible_at(SendThreshold::default()));
        let assessed = self.assessment()?.observed_price(GOLD, proposal.value());
        assert_eq!(assessed.reference_source(), proposal.reference());
        assert_eq!(assessed.deviation(), Some(Deviation::NoReference));
        match repair {
            Some(price) => {
                assert_eq!(proposal.basis(), PriceBasis::PriorOnly);
                assert_eq!(
                    proposal.reference(),
                    Some(PriceReferenceSource::CommodityAverage)
                );
                assert_eq!(proposal.value(), price.parse()?);
            }
            None => {
                assert_eq!(proposal.basis(), PriceBasis::AsRead);
                assert_eq!(proposal.comparison(), PriceMatch::NoReference);
                assert_eq!(proposal.value(), "2010".parse()?);
                assert_eq!(assessed.reference(), None);
            }
        }
        Ok(())
    }
}
