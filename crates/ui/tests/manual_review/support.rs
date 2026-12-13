// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual review fixtures built through the public Reporting application.

#[path = "../resources/reporting.rs"]
mod shared;

use egui_kittest::kittest::{NodeT, Queryable};
use shared::{Cache, Fixed, Repository};
pub use shared::{empty_snapshot, outdated, review_prices};
use tallyline_reference_data::api::ReferenceApplication;
use tallyline_reference_data::api::model::{
    CachedReference, EndpointData, ReferenceSnapshot, UexEnvironment,
};
use tallyline_reporting::api::ReportingApplication;
use tallyline_reporting::api::model::{ManualReview, Report, ReportId};
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp};
use tallyline_ui::api::{Catalogue, ShellState};

pub fn review() -> Result<(ManualReview, ReferenceSnapshot), Box<dyn std::error::Error>> {
    review_prices("200", "100")
}

#[path = "../resources/fonts.rs"]
mod font_fixture;
pub use font_fixture::font_files as fonts;

pub fn without_prior() -> Result<(ManualReview, ReferenceSnapshot), Box<dyn std::error::Error>> {
    let (review, _) = review()?;
    let report = review.report().clone();
    let version = report.version();
    let snapshot = ReferenceApplication::load(Cache(Vec::new()), Fixed::RECENT)?
        .snapshot(UexEnvironment::Live);
    let mut app = ReportingApplication::new(Repository(report), Fixed::RECENT);
    Ok((
        app.review_manual(ReportId(1), version, &snapshot)?,
        snapshot,
    ))
}

pub fn average(
    value: &str,
) -> Result<(ManualReview, ReferenceSnapshot), Box<dyn std::error::Error>> {
    use tallyline_reference_data::api::model::{Commodity, CommodityAverages};

    let (review, _) = review_prices(value, "100")?;
    let mut report = review.report().clone();
    let row = report.rows().first().ok_or("missing price")?.id();
    report.set_status(row, None)?;
    let commodity = Commodity::new(
        CommodityId(42),
        "Gold",
        "GOLD",
        true,
        CommodityAverages::new(Some("100".parse()?), None),
    );
    let snapshot = ReferenceApplication::load(
        Cache(vec![CachedReference::new(
            Timestamp::from_seconds(950),
            EndpointData::Commodities(vec![commodity]),
        )]),
        Fixed::RECENT,
    )?
    .snapshot(UexEnvironment::Live);
    Ok((review_report(report, &snapshot)?, snapshot))
}

pub fn execute(
    review: &ManualReview,
    command: &tallyline_ui::api::model::ManualReviewCommand,
) -> Result<ManualReview, Box<dyn std::error::Error>> {
    let mut app = ReportingApplication::new(Repository(review.report().clone()), Fixed::RECENT);
    Ok(shared::assess(&mut app, command)?)
}

pub fn harness(
    shell: ShellState,
) -> Result<egui_kittest::Harness<'static, ShellState>, Box<dyn std::error::Error>> {
    localised_harness(shell, Catalogue::english()?)
}

pub fn localised_harness(
    shell: ShellState,
    catalogue: Catalogue,
) -> Result<egui_kittest::Harness<'static, ShellState>, Box<dyn std::error::Error>> {
    let mut fonts = Some(fonts()?);
    Ok(egui_kittest::Harness::builder()
        .with_size(egui::vec2(1200.0, 1900.0))
        .build_ui_state(
            move |ui, state| {
                if let Some(fonts) = fonts.take() {
                    tallyline_ui::api::configure_fonts(ui.ctx(), fonts);
                }
                tallyline_ui::api::show_manual_editor(ui, state, &catalogue);
            },
            shell,
        ))
}

pub fn review_report(
    report: Report,
    snapshot: &ReferenceSnapshot,
) -> Result<ManualReview, Box<dyn std::error::Error>> {
    let id = report.id();
    let version = report.version();
    Ok(ReportingApplication::new(Repository(report), Fixed::RECENT)
        .review_manual(id, version, snapshot)?)
}

pub fn reviewed_editor(
    catalogue: &Catalogue,
    review: &ManualReview,
    snapshot: &ReferenceSnapshot,
) -> Result<egui_kittest::Harness<'static, ShellState>, Box<dyn std::error::Error>> {
    use tallyline_ui::api::model::{BackgroundEvent, ManualCommand, ManualReviewAction};

    let report = review.report();
    let mut shell = ShellState::default();
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report.clone()],
        selected: Some(report.id()),
    });
    shell.receive(BackgroundEvent::ReferenceUpdated {
        live: snapshot.clone(),
        ptu: empty_snapshot(UexEnvironment::Ptu)?,
        observed_at: Timestamp::from_seconds(1000),
    });
    let mut harness = localised_harness(shell, catalogue.clone())?;
    harness.run();
    let Some(ManualCommand::Review(request)) = harness.state_mut().manual_mut().take_command()
    else {
        return Err("expected passive reassessment".into());
    };
    assert_eq!(request.action, ManualReviewAction::Reassess);
    assert_eq!(request.expected, report.version());
    harness
        .state_mut()
        .receive(BackgroundEvent::ReportReviewed {
            expected: request.expected,
            review: review.clone().into(),
            snapshot: snapshot.clone(),
        });
    harness.run();
    assert!(!harness.state().dialogs().manual_confirmation_open());
    assert!(
        harness
            .query_by_label(catalogue.text("review.title"))
            .is_some()
    );
    Ok(harness)
}

pub fn comparison(harness: &egui_kittest::Harness<'_, ShellState>, field: &str) -> Option<String> {
    harness
        .get_by_role_and_label(egui::Role::TextInput, field)
        .accesskit_node()
        .data()
        .description()
        .map(str::to_owned)
}

pub fn stock_review() -> Result<(ManualReview, ReferenceSnapshot), Box<dyn std::error::Error>> {
    let (review, snapshot) = review()?;
    let mut report = review.report().clone();
    let row = report
        .rows()
        .first()
        .ok_or("missing stock fixture row")?
        .id();
    report.set_stock(row, Some("100".parse()?))?;
    let version = report.version();
    let mut app = ReportingApplication::new(Repository(report), Fixed::RECENT);
    Ok((
        app.review_manual(ReportId(1), version, &snapshot)?,
        snapshot,
    ))
}
