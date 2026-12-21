// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved findings stay attributable to their original pages and catalogue.

use super::{CommodityId, UiLanguage, activate, capture_id, open_with, settings};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};
use tallyline_workflows::api::model::{
    CatalogueComparison, ScrollCoverage, ScrollGap, UnlistedCommodity,
};

const OPEN: &str = "Show findings at save time";

#[test]
fn saved_findings_keep_the_original_page_numbers_and_relocalise_in_place() -> Result<(), String> {
    let mut harness = open_with(|draft| {
        let findings = &mut draft.findings;
        findings.scroll =
            ScrollCoverage::Gaps(vec![ScrollGap::Between(capture_id(1), capture_id(2))]);
        findings.names.clipped = true;
        findings.partial_only.push(CommodityId(23));
        findings.catalogue = CatalogueComparison::Compared {
            unobserved: vec![CommodityId(30), CommodityId(31), CommodityId(32)],
            unlisted: vec![
                UnlistedCommodity::UnexpectedCommodity(CommodityId(42)),
                UnlistedCommodity::InconsistentSide(CommodityId(43)),
            ],
        };
        Ok(())
    })?;
    let gap = "Gap between pages 1 and 2";
    assert!(harness.query_by_label(gap).is_none());
    activate(&mut harness, OPEN);
    harness.get_by_label(gap);
    harness.get_by_label("Only partly visible · 23");
    harness.get_by_label("Not observed · 30");
    harness.get_by_label("Findings page 1 of 2");
    assert!(harness.query_by_label("Not observed · 32").is_none());
    activate(&mut harness, "More findings");
    harness.get_by_label("Not observed · 32");
    harness.get_by_label("Not listed at this terminal · 42");
    harness.get_by_label("Listed on the opposite side · 43");
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let catalogue = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    let review = include_str!("../../../languages/de-DE/review.ftl");
    let page = crate::translation::german(
        include_str!("../../../languages/de-DE/home.ftl"),
        "home-ocr_finding_page",
        &[("number", "2"), ("total", "2")],
    )
    .ok_or("German page position")?;
    let opposite = crate::translation::german(review, "review-group_opposite", &[("name", "43")])
        .ok_or("German side hint")?;
    let between = crate::translation::german(
        review,
        "review-group_between",
        &[("first", "1"), ("second", "2")],
    )
    .ok_or("German page gap")?;
    harness.get_by_label(&page);
    harness.get_by_label(&opposite);
    activate(&mut harness, catalogue.text("home.ocr_previous_findings"));
    harness.get_by_label(&between);
    activate(&mut harness, catalogue.text("home.ocr_hide_findings"));
    assert!(harness.query_by_label(&between).is_none());
    assert!(
        harness
            .get_by_label(catalogue.text("home.ocr_findings"))
            .is_focused()
    );
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_panel_request().is_none());
    assert!(shell.take_submission_command().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn complete_scroll_does_not_hide_unobserved_goods() -> Result<(), String> {
    let mut harness = open_with(|draft| {
        draft.findings.scroll = ScrollCoverage::Complete;
        draft.findings.full_coverage = true;
        draft.findings.catalogue = CatalogueComparison::Compared {
            unobserved: vec![CommodityId(30)],
            unlisted: Vec::new(),
        };
        Ok(())
    })?;
    harness.get_by_label("Capture may be incomplete");
    activate(&mut harness, OPEN);
    harness.get_by_label("Not observed · 30");
    harness.get_by_label_contains("The scroll track has no gaps");
    Ok(())
}

#[test]
fn the_summary_and_active_amounts_keep_the_saved_side_finding() -> Result<(), String> {
    let mut harness = open_with(|draft| {
        draft.findings.catalogue = CatalogueComparison::Compared {
            unobserved: vec![CommodityId(30), CommodityId(31)],
            unlisted: vec![
                UnlistedCommodity::UnexpectedCommodity(CommodityId(42)),
                UnlistedCommodity::UnverifiedSide(CommodityId(43)),
            ],
        };
        Ok(())
    })?;
    let totals = "At save time · Not observed 2 · Unlisted on this side 2";
    harness.get_by_label(totals);
    harness.get_by_label("At save time · Not listed at this terminal · 42");
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(crate::age::cached_event(
        super::super::super::shop::commodity_list(),
    )?);
    harness.run();
    harness.get_by_label(totals);
    let warning = "At save time · Not listed at this terminal · Agricium (42)";
    harness.get_by_label(warning);
    for label in ["Price · 2,700.5 aUEC/SCU", "Stock · 0 SCU"] {
        let amount = harness.get_by_label(label);
        let description = amount
            .accesskit_node()
            .data()
            .description()
            .ok_or("amount")?;
        assert!(description.contains(warning), "{description}");
    }
    activate(&mut harness, OPEN);
    harness.get_by_label("Not listed at this terminal · Agricium (42)");
    activate(&mut harness, "Next commodity");
    harness.get_by_label("At save time · Check the trade side · 43");
    assert!(harness.query_by_label(warning).is_none());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn no_comparison_is_distinct_from_an_empty_side_even_without_working_rows() -> Result<(), String> {
    let absent = "The catalogue could not be compared when this draft was saved.";
    for comparison in [
        CatalogueComparison::NoReference,
        CatalogueComparison::LimitExceeded,
        CatalogueComparison::SideConflict,
    ] {
        let mut harness = open_with(|draft| {
            draft.findings.catalogue = comparison;
            Ok(())
        })?;
        harness.get_by_label(absent);
        activate(&mut harness, OPEN);
        harness.get_by_label(absent);
        assert!(harness.query_by_label_contains("Not observed 0").is_none());
    }
    let mut harness = open_with(|draft| {
        draft.choices.clear();
        draft.findings.catalogue = CatalogueComparison::EmptySide {
            unlisted: vec![UnlistedCommodity::InconsistentSide(CommodityId(42))],
        };
        Ok(())
    })?;
    harness.get_by_label("At save time · UEX listed no goods on this side · Resolved goods 1");
    assert!(harness.query_by_label(absent).is_none());
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(crate::age::cached_event(
        super::super::super::shop::commodity_list(),
    )?);
    harness.run();
    activate(&mut harness, OPEN);
    harness.get_by_label("Listed on the opposite side · Agricium (42)");
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_comparison().is_none());
    assert!(shell.take_ocr_panel_request().is_none());
    assert!(shell.take_ocr_decision().is_none());
    Ok(())
}
