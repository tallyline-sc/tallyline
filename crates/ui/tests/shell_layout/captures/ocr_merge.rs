// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard comparison, field choices and explicit merge confirmation.

use super::super::recovery::{activate, raster_with_scroll};
use super::{manual, saved, settings};
use crate::Fixture;
use egui::{Key, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_reporting::api::model::ReportId;
use tallyline_shared_kernel::api::model::{CommodityId, Timestamp};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::model::{
    OcrDraftError, OcrMergePreview, PanelCopyFailure, PanelView, Theme, UiLanguage,
};

const OPEN: &str = "Compare saved drafts";
const CLOSE: &str = "Hide draft comparison";
const ASK: &str = "Compare with OCR draft 2";

fn open() -> Result<Harness<'static, Fixture>, String> {
    at_zoom(1.)
}

fn at_zoom(zoom: f32) -> Result<Harness<'static, Fixture>, String> {
    let mut harness = crate::configured_shell(egui::vec2(800., 640.), Theme::HighContrast, zoom)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(settings(UiLanguage::English));
    shell.leave_settings();
    shell.receive(manual());
    shell.receive(BackgroundEvent::OcrDraftsLoaded(Ok((1..=6)
        .map(ReportId)
        .collect())));
    harness.run();
    activate(&mut harness, "Inspect OCR draft 1");
    let shell = &mut harness.state_mut().shell;
    let (ticket, id) = shell.take_ocr_request().ok_or("open")?;
    shell.receive(BackgroundEvent::OcrOpened {
        ticket,
        checked: Timestamp::from_seconds(120),
        result: Ok(saved(id)?),
    });
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_merge().is_none());
    activate(&mut harness, OPEN);
    Ok(harness)
}

#[test]
fn keyboard_comparison_separates_price_and_zero_stock_and_survives_language_change()
-> Result<(), String> {
    let mut harness = open()?;
    assert_eq!(
        harness
            .get_by_label(CLOSE)
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
    assert!(harness.state_mut().shell.take_ocr_merge().is_none());
    activate(&mut harness, ASK);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_merge().ok_or("comparison")?;
    assert_eq!(request.other, ReportId(2));
    assert!(shell.take_ocr_merge().is_none());
    let mut other = candidate(request.other)?;
    let row = other.choices.get_mut(&CommodityId(42)).ok_or("row")?;
    row.price.as_mut().ok_or("price")?.value = "3500".parse().map_err(|_| "price")?;
    row.stock = None;
    let preview = OcrMergePreview::compare(&request.shown, &request.shown, &other)
        .map_err(|e| format!("{e:?}"))?;
    shell.receive(BackgroundEvent::OcrMergeCompared {
        ticket: request.ticket,
        result: Ok(preview),
    });
    harness.run();
    harness.get_by_label("Difference 1 of 2");
    harness.get_by_label("Draft 1 · Price · 2,700.5 aUEC/SCU");
    harness.get_by_label("Draft 2 · Price · 3,500 aUEC/SCU");
    harness.get_by_label("Check the game versions before merging.");
    activate(&mut harness, "Next difference");
    harness.get_by_label("Draft 1 · Stock · 0 SCU");
    harness.get_by_label("Draft 2 · Stock · No value selected");
    let previous = "Previous difference";
    crate::control_paint::assert_focused_visible(
        &harness,
        &harness.get_by_label(previous),
        previous,
    )?;
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let de = Catalogue::german().map_err(|e| e.to_string())?;
    let back = de.text("home.ocr_merge_back");
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(back), back)?;
    harness.key_press(Key::Space);
    harness.run();
    let title = crate::translation::german(
        include_str!("../../../languages/de-DE/home.ftl"),
        "home-ocr_merge_position",
        &[("number", "1"), ("total", "2")],
    )
    .ok_or("position")?;
    harness.get_by_label(&title);
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_merge().is_none());
    assert!(shell.take_ocr_panel_request().is_none());
    assert!(shell.take_ocr_decision().is_none());
    assert!(shell.take_submission_command().is_none());
    Ok(())
}

#[test]
fn cancelling_a_read_ignores_its_reply_and_all_drafts_are_reachable() -> Result<(), String> {
    let mut harness = open()?;
    activate(&mut harness, ASK);
    let request = harness
        .state_mut()
        .shell
        .take_ocr_merge()
        .ok_or("first read")?;
    activate(&mut harness, CLOSE);
    assert!(harness.query_by_label(ASK).is_none());
    activate(&mut harness, OPEN);
    for _ in 0..4 {
        activate(&mut harness, "Next draft to compare");
    }
    let last = "Compare with OCR draft 6";
    activate(&mut harness, last);
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_merge().is_none());
    shell.receive(BackgroundEvent::OcrMergeCompared {
        ticket: request.ticket,
        result: Err(OcrDraftError::Grouping),
    });
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let next = shell.take_ocr_merge().ok_or("latest read")?;
    assert_ne!(request.ticket, next.ticket);
    assert_eq!(next.other, ReportId(6));
    shell.receive(BackgroundEvent::OcrMergeCompared {
        ticket: next.ticket,
        result: Err(OcrDraftError::Conflict),
    });
    harness.run();
    harness.get_by_label("A draft changed. Reopen the draft and compare again.");
    harness.get_by_role_and_label(Role::Button, last);
    assert!(harness.state_mut().shell.take_ocr_request().is_none());
    Ok(())
}

fn candidate(id: ReportId) -> Result<Box<super::OcrDraft>, String> {
    super::saved_page(id, 2)
}

#[test]
fn status_and_sizes_compare_independently_of_the_numeric_fields() -> Result<(), String> {
    let mut harness = open()?;
    activate(&mut harness, ASK);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_merge().ok_or("comparison")?;
    let mut other = candidate(request.other)?;
    super::panels::originals(&mut other)?;
    let row = other.choices.get_mut(&CommodityId(42)).ok_or("row")?;
    row.status = std::num::NonZeroU8::new(1);
    row.sizes = row.sources.first().copied();
    let result = OcrMergePreview::compare(&request.shown, &request.shown, &other);
    shell.receive(BackgroundEvent::OcrMergeCompared {
        ticket: request.ticket,
        result,
    });
    harness.run();
    harness.get_by_label("Draft 1 · Status · No value selected");
    harness.get_by_label("Draft 2 · Status · 1");
    activate(&mut harness, "Next difference");
    harness.get_by_label("Draft 1 · Container sizes · No value selected");
    harness.get_by_label("Draft 2 · Container sizes · 8, 16, 24, 32 SCU");
    activate(&mut harness, "Next draft to compare");
    assert!(harness.query_by_label("Previous difference").is_none());
    assert!(harness.state_mut().shell.take_ocr_merge().is_none());
    Ok(())
}

#[test]
fn overlapping_sources_and_different_sides_cannot_form_a_pair() -> Result<(), String> {
    let first = saved(ReportId(1))?;
    let overlap = saved(ReportId(2))?;
    let mut other = candidate(ReportId(2))?;
    other.key = super::ReportKey::new(
        super::TerminalId(11),
        super::TradeSide::Sell,
        super::GameEnvironment::Live,
    )
    .map_err(|error| format!("{error:?}"))?;
    for draft in [overlap, other] {
        assert_eq!(
            OcrMergePreview::compare(&first, &first, &draft),
            Err(OcrDraftError::Grouping)
        );
    }
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_13__joint_order_needs_a_request_and_keeps_unmeasured_pages_visible() -> Result<(), String>
{
    let Compared {
        mut harness,
        request,
        other,
    } = pair_for_order()?;
    assert!(harness.state_mut().shell.take_ocr_order().is_none());
    let check = "Check combined page order";
    activate(&mut harness, check);
    let shell = &mut harness.state_mut().shell;
    let order = shell.take_ocr_order().ok_or("order")?;
    assert!(shell.take_ocr_order().is_none());
    let result = order.pair.page_order(&request.shown, &other, |_| {
        super::panels::flat_panels().map_err(|_| PanelCopyFailure::Unavailable)
    });
    shell.receive(BackgroundEvent::OcrPagesOrdered {
        ticket: order.ticket,
        result,
    });
    harness.run();
    harness.get_by_label("Combined page 1 of 2");
    harness.get_by_label("Draft 1 · Source page 1");
    harness.get_by_label("Scroll position unavailable for this page.");
    activate(&mut harness, "Next combined page");
    harness.get_by_label("Draft 2 · Source page 1");
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let de = Catalogue::german().map_err(|e| e.to_string())?;
    let back = de.text("home.ocr_order_back");
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(back), back)?;
    harness.key_press(Key::Space);
    harness.run();
    harness.get_by_label(de.text("home.ocr_order_next"));
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::English));
    harness.run();
    activate(&mut harness, check);
    let stale = harness
        .state_mut()
        .shell
        .take_ocr_order()
        .ok_or("recheck")?;
    activate(&mut harness, "Next draft to compare");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrPagesOrdered {
            ticket: stale.ticket,
            result: Err(OcrDraftError::Conflict),
        });
    harness.run();
    assert!(harness.query_by_label(check).is_none());
    assert!(
        harness
            .query_by_label("A draft changed. Reopen the draft and compare again.")
            .is_none()
    );
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_panel_request().is_none());
    assert!(shell.take_ocr_decision().is_none());
    assert!(shell.take_submission_command().is_none());
    Ok(())
}

#[test]
fn the_two_edges_of_a_gap_use_combined_positions_and_original_addresses() -> Result<(), String> {
    let Compared {
        mut harness,
        request,
        other,
    } = pair_for_order()?;
    let check = "Check combined page order";
    activate(&mut harness, check);
    let shell = &mut harness.state_mut().shell;
    let order = shell.take_ocr_order().ok_or("first order")?;
    shell.receive(BackgroundEvent::OcrPagesOrdered {
        ticket: order.ticket,
        result: Err(OcrDraftError::Evidence(PanelCopyFailure::MissingOrChanged)),
    });
    harness.run();
    harness.get_by_label(
        "Could not check the page order. Check that the saved images are available and try again.",
    );
    activate(&mut harness, check);
    let shell = &mut harness.state_mut().shell;
    let order = shell.take_ocr_order().ok_or("retry")?;
    let result = order.pair.page_order(&request.shown, &other, |page| {
        let span = if page.image.origin().id == super::capture_id(1) {
            160..244
        } else {
            0..100
        };
        let image = raster_with_scroll(Some(span)).map_err(|_| PanelCopyFailure::Unavailable)?;
        Ok(PanelView {
            shop: image
                .crop([160, 10, 550, 300])
                .map_err(|_| PanelCopyFailure::Unavailable)?,
            location: image
                .crop([2, 10, 148, 50])
                .map_err(|_| PanelCopyFailure::Unavailable)?,
        })
    });
    shell.receive(BackgroundEvent::OcrPagesOrdered {
        ticket: order.ticket,
        result,
    });
    harness.run();
    harness.get_by_label("Combined page 1 of 2");
    harness.get_by_label("Draft 2 · Source page 1");
    harness.get_by_label("Gap between pages 1 and 2");
    activate(&mut harness, "Next combined page");
    harness.get_by_label("Draft 1 · Source page 1");
    harness.get_by_label("Gap between pages 1 and 2");
    assert!(
        harness
            .query_by_label("The combined scroll track has no gaps.")
            .is_none()
    );
    Ok(())
}

struct Compared {
    harness: Harness<'static, Fixture>,
    request: Box<tallyline_ui::api::model::OcrMergeRequest>,
    other: Box<super::OcrDraft>,
}

fn pair_for_order() -> Result<Compared, String> {
    let mut harness = open()?;
    activate(&mut harness, ASK);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_merge().ok_or("comparison")?;
    let other = candidate(request.other)?;
    let result = OcrMergePreview::compare(&request.shown, &request.shown, &other);
    shell.receive(BackgroundEvent::OcrMergeCompared {
        ticket: request.ticket,
        result,
    });
    harness.run();
    Ok(Compared {
        harness,
        request,
        other,
    })
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_ocr_13__keyboard_merge_needs_all_values_and_a_separate_confirmation() -> Result<(), String> {
    let mut harness = at_zoom(2.)?;
    activate(&mut harness, ASK);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_merge().ok_or("comparison")?;
    let mut other = candidate(request.other)?;
    let row = other.choices.get_mut(&CommodityId(42)).ok_or("row")?;
    row.price.as_mut().ok_or("price")?.value = "3500".parse().map_err(|_| "price")?;
    row.stock = None;
    let result = OcrMergePreview::compare(&request.shown, &request.shown, &other);
    shell.receive(BackgroundEvent::OcrMergeCompared {
        ticket: request.ticket,
        result,
    });
    harness.run();
    let review = "Review merge";
    let save = "Merge into draft 1";
    assert!(
        harness
            .get_by_label(review)
            .accesskit_node()
            .data()
            .is_disabled()
    );
    activate(&mut harness, "Use value from draft 2");
    harness.get_by_label("Selected draft 2");
    activate(&mut harness, "Next difference");
    assert!(
        harness
            .get_by_label(review)
            .accesskit_node()
            .data()
            .is_disabled()
    );
    activate(&mut harness, "Use value from draft 1");
    harness.get_by_label("Selected draft 1");
    assert!(harness.state_mut().shell.take_ocr_combine().is_none());
    activate(&mut harness, review);
    harness.get_by_label("Draft 2 will close. All source pages move to draft 1.");
    let back = "Back to differences";
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(back), back)?;
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::German));
    harness.run();
    let de = Catalogue::german().map_err(|e| e.to_string())?;
    let label = de.text("home.ocr_combine_back");
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(label), label)?;
    harness.key_press(Key::Space);
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(settings(UiLanguage::English));
    harness.run();
    assert!(harness.query_by_label(save).is_none());
    assert!(harness.state_mut().shell.take_ocr_combine().is_none());
    activate(&mut harness, review);
    activate(&mut harness, save);
    let shell = &mut harness.state_mut().shell;
    let command = shell.take_ocr_combine().ok_or("save")?;
    assert_eq!(command.plan.selected(0), Some(ReportId(2)));
    assert_eq!(command.plan.selected(1), Some(ReportId(1)));
    assert!(shell.take_ocr_combine().is_none());
    assert!(shell.take_submission_command().is_none());
    harness.run();
    assert!(
        harness
            .get_by_label(CLOSE)
            .accesskit_node()
            .data()
            .is_disabled()
    );
    assert!(
        harness
            .get_by_label("Close OCR draft 1")
            .accesskit_node()
            .data()
            .is_disabled()
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrCombined {
            ticket: command.ticket,
            result: Ok(()),
        });
    harness.run();
    harness.get_by_label("Merged into OCR draft 1. Review the combined draft.");
    harness.get_by_label("Inspect OCR draft 1");
    assert!(harness.query_by_label("Inspect OCR draft 2").is_none());
    Ok(())
}

#[test]
fn a_failed_merge_keeps_both_drafts_and_needs_an_explicit_retry() -> Result<(), String> {
    let Compared { mut harness, .. } = pair_for_order()?;
    activate(&mut harness, "Review merge");
    let save = "Merge into draft 1";
    activate(&mut harness, save);
    let shell = &mut harness.state_mut().shell;
    let failed = shell.take_ocr_combine().ok_or("first")?;
    shell.receive(BackgroundEvent::OcrCombined {
        ticket: failed.ticket,
        result: Err(OcrDraftError::Unavailable),
    });
    harness.run();
    harness.get_by_label("Could not merge. Check the saved images and try again.");
    assert!(harness.state_mut().shell.take_ocr_combine().is_none());
    activate(&mut harness, save);
    let shell = &mut harness.state_mut().shell;
    let retry = shell.take_ocr_combine().ok_or("retry")?;
    shell.receive(BackgroundEvent::OcrCombined {
        ticket: failed.ticket,
        result: Ok(()),
    });
    shell.receive(BackgroundEvent::OcrCombined {
        ticket: retry.ticket,
        result: Err(OcrDraftError::Conflict),
    });
    harness.run();
    harness.get_by_label("A draft changed. Reopen the draft and compare again.");
    harness.get_by_label("Inspect OCR draft 2");
    assert!(harness.query_by_label(save).is_none());
    Ok(())
}

#[test]
fn a_unique_row_is_retained_and_the_worker_can_refuse_an_expired_partner() -> Result<(), String> {
    let mut harness = open()?;
    activate(&mut harness, ASK);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_merge().ok_or("comparison")?;
    let mut other = candidate(request.other)?;
    other.choices.clear();
    let result = OcrMergePreview::compare(&request.shown, &request.shown, &other);
    shell.receive(BackgroundEvent::OcrMergeCompared {
        ticket: request.ticket,
        result,
    });
    harness.run();
    harness.get_by_label("Only draft 1 contains this commodity. Its values stay selected.");
    assert!(harness.query_by_label("Use value from draft 2").is_none());
    activate(&mut harness, "Review merge");
    activate(&mut harness, "Merge into draft 1");
    let shell = &mut harness.state_mut().shell;
    let command = shell.take_ocr_combine().ok_or("command")?;
    assert_eq!(command.plan.selected(0), Some(ReportId(1)));
    assert_eq!(command.plan.selected(1), Some(ReportId(1)));
    shell.receive(BackgroundEvent::OcrCombined {
        ticket: command.ticket,
        result: Err(OcrDraftError::Invalid),
    });
    harness.run();
    harness
        .get_by_label("Cannot merge these drafts. Check the 24-hour limit and reopen both drafts.");
    harness.get_by_label("Inspect OCR draft 2");
    Ok(())
}
