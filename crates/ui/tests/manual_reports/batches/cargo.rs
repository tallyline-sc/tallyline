// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only size references in manual commodity rows.

use super::support;
use egui_kittest::kittest::Queryable;
use std::num::NonZeroU8;
use std::sync::Arc;
use tallyline_reference_data::api::ReferenceApplication;
use tallyline_reference_data::api::model::{
    AcceptedLocalPrior, AcceptedPriorContext, PriorValues, UexEnvironment,
};
use tallyline_shared_kernel::api::model::{
    CommodityId, ContainerSize, ReportId, SubmissionJobId, TerminalId, Timestamp, TradeSide,
};
use tallyline_ui::api::model::BackgroundEvent;

#[test]
fn size_reference_does_not_create_an_observation() -> Result<(), Box<dyn std::error::Error>> {
    let mut harness = support::harness(&[42, 77])?;
    for label in [
        "Container sizes for commodity 42 · Not sent – manual entry",
        "Sizes for commodity 42 · UEX reference · 8, 16, 24 SCU · Age at last update: 20 seconds",
        "Container sizes for commodity 77 · Not sent – manual entry",
    ] {
        harness.get_by_label(label);
    }
    assert_eq!(support::value(&harness, 42)?, "");
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    Ok(())
}

fn accepted(
    commodity: CommodityId,
    sizes: Vec<ContainerSize>,
) -> Result<AcceptedLocalPrior, Box<dyn std::error::Error>> {
    Ok(AcceptedLocalPrior::new(
        Arc::new(AcceptedPriorContext {
            report: ReportId(9),
            report_version: 10,
            submission: SubmissionJobId(3),
            environment: UexEnvironment::Live,
            terminal: TerminalId(11),
            side: TradeSide::Buy,
            game_version: "4.10.2".to_owned(),
            observed_at: Timestamp::from_seconds(110),
            accepted_at: Timestamp::from_seconds(115),
        }),
        commodity,
        PriorValues {
            price: "135".parse()?,
            stock: "17".parse()?,
            status: NonZeroU8::new(4),
            container_sizes: sizes,
        },
    )?)
}

#[test]
fn size_source_expires_from_its_own_observation_to_the_millisecond()
-> Result<(), Box<dyn std::error::Error>> {
    let mut harness = support::harness(&[42])?;
    let app = ReferenceApplication::load(support::Cache("100"), support::Fixed)?;
    let limit = (110 + 15 * 86_400) * 1_000;
    let local =
        "Sizes for commodity 42 · Your accepted report · 32 SCU · Age at last update: 15 days";
    let remote =
        "Sizes for commodity 42 · UEX reference · 8, 16, 24 SCU · Age at last update: 15 days";
    for (sizes, time, expected, other, stale) in [
        (vec![ContainerSize::Scu32], limit, local, remote, false),
        (vec![ContainerSize::Scu32], limit + 1, local, remote, true),
        (Vec::new(), limit, remote, local, true),
    ] {
        let live = app
            .snapshot(UexEnvironment::Live)
            .with_local_priors(&[accepted(CommodityId(42), sizes)?])?;
        harness
            .state_mut()
            .receive(BackgroundEvent::ReferenceUpdated {
                live,
                ptu: app.snapshot(UexEnvironment::Ptu),
                observed_at: Timestamp::from_millis(time),
            });
        harness.run();
        harness.get_by_label(expected);
        assert!(harness.query_by_label(other).is_none());
        assert_eq!(
            harness.query_by_label("Reference outdated").is_some(),
            stale
        );
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    }
    Ok(())
}

#[test]
fn a_local_size_reference_does_not_offer_a_uex_takeover() -> Result<(), Box<dyn std::error::Error>>
{
    let mut harness = support::harness(&[44])?;
    let app = ReferenceApplication::load(support::Cache("100"), support::Fixed)?;
    let local = accepted(CommodityId(44), vec![ContainerSize::Scu8])?;
    let live = app
        .snapshot(UexEnvironment::Live)
        .with_local_priors(&[local])?;
    harness
        .state_mut()
        .receive(BackgroundEvent::ReferenceUpdated {
            live,
            ptu: app.snapshot(UexEnvironment::Ptu),
            observed_at: Timestamp::from_seconds(120),
        });
    harness.run();
    harness.get_by_label(
        "Sizes for commodity 44 · Your accepted report · 8 SCU · Age at last update: 10 seconds",
    );
    harness.get_by_label("No UEX reference");
    assert!(harness.query_by_label("No reference value").is_none());
    assert!(
        harness
            .query_by_label("Take over UEX values for commodity 44")
            .is_none()
    );
    assert_eq!(support::value(&harness, 44)?, "");
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    Ok(())
}
