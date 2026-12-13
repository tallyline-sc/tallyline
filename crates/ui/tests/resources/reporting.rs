// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! In-memory draft storage and dated reference prices for desktop widget exercises.

use tallyline_game::api::model::GameEnvironment;
use tallyline_reference_data::api::model::{
    CachedReference, EndpointData, PricePrior, PriorProvenance, PriorValues, ReferenceSnapshot,
    TerminalPriors, UexEnvironment,
};
use tallyline_reference_data::api::{ReferenceApplication, ReferenceDataCache};
use tallyline_reporting::api::model::{ManualReview, Report, ReportId, ReportKey};
use tallyline_reporting::api::{ReportRepository, ReportingApplication, RepositoryError};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp, TradeSide};
use tallyline_ui::api::model::ManualReviewCommand;

#[derive(Clone, Copy)]
pub struct Fixed(Timestamp);

impl Fixed {
    pub const RECENT: Self = Self(Timestamp::from_seconds(1000));
    pub const LATER: Self = Self(Timestamp::from_seconds(900 + 16 * 86_400));
}

impl Clock for Fixed {
    fn now(&self) -> Timestamp {
        self.0
    }
}

pub struct Repository(pub Report);
impl ReportRepository for Repository {
    fn create_manual(
        &mut self,
        _: ReportKey,
        _: Timestamp,
        _: Option<&str>,
    ) -> Result<Report, RepositoryError> {
        Err(RepositoryError::Invalid)
    }
    fn load_draft(&mut self, id: ReportId) -> Result<Option<Report>, RepositoryError> {
        Ok((self.0.id() == id).then(|| self.0.clone()))
    }
    fn drafts(&mut self) -> Result<Vec<Report>, RepositoryError> {
        Ok(vec![self.0.clone()])
    }
    fn save_draft(&mut self, report: &Report, expected: u64) -> Result<(), RepositoryError> {
        if self.0.version() != expected {
            return Err(RepositoryError::Conflict);
        }
        self.0 = report.clone();
        Ok(())
    }
}
pub struct Cache(pub Vec<CachedReference>);
impl ReferenceDataCache for Cache {
    type Error = std::convert::Infallible;
    fn load(&mut self) -> Result<Vec<CachedReference>, Self::Error> {
        Ok(self.0.clone())
    }
    fn replace(&mut self, _: &CachedReference) -> Result<(), Self::Error> {
        Ok(())
    }
}
pub fn review_prices(
    value: &str,
    reference: &str,
) -> Result<(ManualReview, ReferenceSnapshot), Box<dyn std::error::Error>> {
    let prior = PricePrior::new(
        CommodityId(42),
        TradeSide::Buy,
        PriorValues {
            price: reference.parse()?,
            stock: "0".parse()?,
            status: std::num::NonZeroU8::new(3),
            container_sizes: vec![],
        },
        PriorProvenance {
            game_version: "4.10.2".to_owned(),
            modified_at: Timestamp::from_seconds(900),
        },
    )?;
    let snapshot = ReferenceApplication::load(
        Cache(vec![CachedReference::new(
            Timestamp::from_seconds(950),
            EndpointData::TerminalPriors(TerminalPriors::new(TerminalId(11), vec![prior])?),
        )]),
        Fixed::RECENT,
    )?
    .snapshot(UexEnvironment::Live);
    let key = ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live)?;
    let mut report = Report::manual(
        ReportId(1),
        key,
        Timestamp::from_seconds(900),
        Some("4.10.2"),
    )?;
    let row = report.add_commodity(CommodityId(42))?;
    report.set_price(row, Some(value.parse()?))?;
    report.set_status(row, std::num::NonZeroU8::new(5))?;
    let version = report.version();
    let mut app = ReportingApplication::new(Repository(report), Fixed::RECENT);
    Ok((
        app.review_manual(ReportId(1), version, &snapshot)?,
        snapshot,
    ))
}

pub fn outdated(
    value: &str,
) -> Result<(ManualReview, ReferenceSnapshot), Box<dyn std::error::Error>> {
    let (review, snapshot) = review_prices(value, "100")?;
    let mut report = review.report().clone();
    let row = report.rows().first().ok_or("missing price")?.id();
    report.set_status(row, None)?;
    let version = report.version();
    let mut app = ReportingApplication::new(Repository(report), Fixed::LATER);
    Ok((
        app.review_manual(ReportId(1), version, &snapshot)?,
        snapshot,
    ))
}

pub fn empty_snapshot(
    environment: UexEnvironment,
) -> Result<ReferenceSnapshot, Box<dyn std::error::Error>> {
    Ok(ReferenceApplication::load(Cache(Vec::new()), Fixed::RECENT)?.snapshot(environment))
}

pub fn assess(
    app: &mut ReportingApplication<Repository, Fixed>,
    command: &ManualReviewCommand,
) -> Result<ManualReview, RepositoryError> {
    use tallyline_reporting::api::model::ReviewField;
    use tallyline_ui::api::model::ManualReviewAction;
    app.set_stock_settings(command.stock_settings);
    let version = match command.action {
        ManualReviewAction::Reassess => command.expected,
        ManualReviewAction::Focus(ReviewField::Price(row)) => app
            .focus_price(command.id, command.expected, row)?
            .version(),
        ManualReviewAction::Focus(ReviewField::Stock(row)) => app
            .focus_stock(command.id, command.expected, row)?
            .version(),
        ManualReviewAction::Focus(ReviewField::Status(row)) => app
            .focus_status(command.id, command.expected, row)?
            .version(),
        ManualReviewAction::Confirm(ReviewField::Price(row)) => app
            .confirm_price(command.id, command.expected, row, &command.snapshot)?
            .version(),
        ManualReviewAction::Confirm(ReviewField::Stock(row)) => app
            .confirm_stock(command.id, command.expected, row, &command.snapshot)?
            .version(),
        ManualReviewAction::Confirm(ReviewField::Status(row)) => app
            .confirm_status(command.id, command.expected, row, &command.snapshot)?
            .version(),
    };
    app.review_manual(command.id, version, &command.snapshot)
}
