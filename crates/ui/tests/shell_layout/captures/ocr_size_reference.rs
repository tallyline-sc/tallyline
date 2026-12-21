// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Size references stay independent of working amounts and price comparisons.

use super::super::{UiLanguage, settings};
use super::{PRICE, Result, TOTAL, check, open_with, references, reviewing};
use egui::{Key, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_reference_data::api::model::PriorValues;
use tallyline_shared_kernel::api::model::{
    CommodityId, ContainerSize, TerminalId, Timestamp, TradeSide, UexEnvironment,
};
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};

const OMITTED: &str = "Container sizes for commodity 42 · Not sent – no sizes adopted";
const SIZE: &str =
    "Sizes for commodity 42 · UEX reference · 8 SCU · Age at last update: 30 seconds";

#[test]
fn the_omitted_size_set_follows_the_reference_and_never_counts_as_a_difference() -> Result<()> {
    let mut harness = reviewing()?;
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(TOTAL);
    harness.get_by_label(OMITTED);
    harness.get_by_label(SIZE);
    let mut witness = GameWitnessView::default();
    witness.settings.environment_mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Live, UexEnvironment::Ptu);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::GameWitnessLoaded(witness));
    harness.run();
    harness.get_by_label(OMITTED);
    assert!(harness.query_by_label(SIZE).is_none());
    assert!(harness.state_mut().shell.take_ocr_comparison().is_none());
    Ok(())
}

#[test]
fn no_selected_fields_require_no_worker() -> Result<()> {
    let mut harness = open_with(|draft| {
        draft.choices.remove(&CommodityId(42));
        Ok(())
    })?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(references("1000")?);
    harness.run();
    harness.get_by_label("Container sizes for commodity 43 · Not sent – no sizes adopted");
    harness.get_by_label(
        "Sizes for commodity 43 · UEX reference · 8 SCU · Age at last update: 30 seconds",
    );
    assert!(harness.state_mut().shell.take_ocr_comparison().is_none());
    Ok(())
}

#[test]
fn accepted_prices_remain_available_without_an_external_cache() -> Result<()> {
    use tallyline_reference_data::api::model::{AcceptedLocalPrior, AcceptedPriorContext};
    use tallyline_reporting::api::model::ReportId;
    use tallyline_shared_kernel::api::model::SubmissionJobId;

    let mut harness = reviewing()?;
    let BackgroundEvent::ReferenceUpdated {
        live,
        ptu,
        observed_at,
    } = crate::age::cached_references(Vec::new())?
    else {
        return Err("reference update".into());
    };
    let local = AcceptedLocalPrior::new(
        std::sync::Arc::new(AcceptedPriorContext {
            report: ReportId(9),
            report_version: 10,
            submission: SubmissionJobId(3),
            environment: UexEnvironment::Live,
            terminal: TerminalId(11),
            side: TradeSide::Buy,
            game_version: "4.10.2".to_owned(),
            observed_at: Timestamp::from_seconds(85),
            accepted_at: Timestamp::from_seconds(90),
        }),
        CommodityId(42),
        PriorValues {
            price: "135".parse()?,
            stock: "17".parse()?,
            status: std::num::NonZeroU8::new(4),
            container_sizes: vec![ContainerSize::Scu32],
        },
    )?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ReferenceUpdated {
            live: live.with_local_priors(&[local])?,
            ptu,
            observed_at,
        });
    harness.run();
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(
        "Sizes for commodity 42 · Your accepted report · 32 SCU · Age at last update: 35 seconds",
    );
    let field = harness.get_by_label(PRICE);
    let text = field
        .accesskit_node()
        .data()
        .description()
        .ok_or("price")?
        .to_owned();
    assert!(text.contains("Your accepted report: 135"), "{text}");
    harness.get_by_label(
        "Price and stock · Compared 2 · No comparable reference 1 · Inconclusive 0 · Unset 1",
    );
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let coverage = crate::translation::german(
        include_str!("../../../languages/de-DE/home.ftl"),
        "home-ocr_coverage",
        &[
            ("compared", "2"),
            ("missing", "1"),
            ("inconclusive", "0"),
            ("unset", "1"),
        ],
    )
    .ok_or("coverage")?;
    harness.get_by_label(&coverage);
    Ok(())
}

#[test]
fn an_adopted_set_alone_can_be_reviewed_with_f8() -> Result<()> {
    let mut harness = open_with(|draft| {
        super::super::cards::originals(draft)?;
        let row = draft.choices.get_mut(&CommodityId(42)).ok_or("row")?;
        row.price = None;
        row.stock = None;
        row.sizes = Some(row.sources[0]);
        Ok(())
    })?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(references("1000")?);
    harness.run();
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label("Working values · Major deviations 0 · Minor deviations 1");
    harness.get_by_label(SIZE);
    harness.key_press(egui::Key::F8);
    harness.run();
    let label = "Container sizes for commodity 42 · 8, 16, 24, 32 SCU · Page 1 · Card 3";
    let target = harness.get_by_role_and_label(Role::Button, label);
    crate::control_paint::assert_focused_visible(&harness, &target, label)?;
    assert!(
        target
            .accesskit_node()
            .data()
            .description()
            .is_some_and(|text| text.contains("Within tolerance"))
    );
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    harness.key_press(Key::Enter);
    harness.run();
    let request = harness
        .state_mut()
        .shell
        .take_ocr_panel_request()
        .ok_or("linked sizes")?;
    assert_eq!(request.key.capture, super::super::capture_id(1));
    harness
        .state_mut()
        .shell
        .receive(super::super::reply(request)?);
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Field detail");
    let back = "Back to field";
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(back), back)?;
    harness.key_press(Key::Space);
    harness.run();
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(label), label)?;
    harness.get_by_label("Working values · Major deviations 0 · Minor deviations 1");
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}
