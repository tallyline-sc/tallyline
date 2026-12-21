// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Voluntary, unconfirmed shop readings on corrected queue images.

#[path = "shop/concurrency.rs"]
mod concurrency;

#[path = "shop/comparison.rs"]
mod comparison;

#[path = "shop/names.rs"]
mod names;

#[path = "shop/sources.rs"]
mod sources;

use super::recovery;
use crate::Fixture;
use egui::accesskit::Live;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_reference_data::api::model::{Commodity, CommodityAverages, EndpointData};
use tallyline_shared_kernel::api::model::{CommodityId, ImageRaster};
use tallyline_ui::api::model::{BackgroundEvent, CaptureInspection, CaptureReview};
use tallyline_workflows::api::model::{
    NameDecision, PanelProposal, ReadingIssue, ShopField, ShopPreviewRow,
};

const PREVIEW: &str = "Read shop locally";
const AREAS: &str = "Preview both areas";

fn without_source<T>(value: T) -> ShopField<T> {
    ShopField {
        value,
        regions: Vec::new(),
    }
}

fn corrected() -> Result<Harness<'static, Fixture>, String> {
    let mut harness = recovery::queue()?;
    correct(&mut harness)?;
    Ok(harness)
}

fn correct(harness: &mut Harness<'_, Fixture>) -> Result<(), String> {
    correct_raster(harness, &recovery::raster()?)
}

fn correct_raster(harness: &mut Harness<'_, Fixture>, raster: &ImageRaster) -> Result<(), String> {
    search_and_correct(harness, raster, recovery::LOCATE)
}

fn search_and_correct(
    harness: &mut Harness<'_, Fixture>,
    raster: &ImageRaster,
    action: &str,
) -> Result<(), String> {
    recovery::activate(harness, action);
    let locate = harness
        .state_mut()
        .shell
        .take_capture_inspection()
        .ok_or("missing search request")?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: locate.ticket,
            result: Ok(CaptureReview::Located(PanelProposal::Measured {
                shop: [[160, 10], [710, 10], [710, 310], [160, 310]],
                location: [[2, 10], [150, 10], [150, 60], [2, 60]],
            })),
        });
    harness.run();
    recovery::activate(harness, "Review corners");
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("8".into()));
    harness.run();
    recovery::activate(harness, AREAS);
    let request = harness
        .state_mut()
        .shell
        .take_capture_inspection()
        .ok_or("missing correction request")?;
    let CaptureInspection::Correct(selection) = request.operation else {
        return Err("Expected corrected panels".into());
    };
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: request.ticket,
            result: Ok(CaptureReview::Corrected(Box::new(
                selection.preview(raster).map_err(|_| "invalid selection")?,
            ))),
        });
    harness.run();
    Ok(())
}

pub(super) fn commodity_list() -> EndpointData {
    EndpointData::Commodities(vec![Commodity::new(
        CommodityId(42),
        "Agricium",
        "AGRI",
        true,
        CommodityAverages::default(),
    )])
}

fn commodities() -> Result<BackgroundEvent, String> {
    crate::age::cached_event(commodity_list())
}

#[test]
fn corrected_shop_readings_require_a_click_and_stay_out_of_the_report() -> Result<(), String> {
    let mut harness = corrected()?;
    assert!(harness.query_by_label(PREVIEW).is_none());
    harness.state_mut().shell.receive(commodities()?);
    harness.run();
    assert!(harness.state_mut().shell.take_shop_check().is_none());
    recovery::activate(&mut harness, PREVIEW);
    let request = harness.state_mut().shell.take_shop_check().unwrap();
    assert!(harness.state_mut().shell.take_shop_check().is_none());
    assert!(harness.state_mut().shell.take_location_check().is_none());
    assert!(harness.get_by_label(PREVIEW).accesskit_node().is_disabled());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket: request.ticket(),
            rows: Some(
                vec![ShopPreviewRow {
                    side: None,
                    commodity: without_source(NameDecision::Unique(CommodityId(42))),
                    price: without_source(Ok("9200.5".parse().unwrap())),
                    quantity: without_source(Err(ReadingIssue::Missing)),
                    sizes: ShopField::default(),
                }]
                .into(),
            ),
        });
    harness.run();
    let warning =
        harness.get_by_label("Check each suggestion against the image. Your report is unchanged.");
    assert_eq!(warning.accesskit_node().live(), Live::Polite);
    harness.get_by_label("Agricium · Price (aUEC/SCU) 9,200.5 · Quantity (SCU) Uncertain · Cargo sizes (SCU) Uncertain");
    assert!(harness.get_by_label(PREVIEW).is_focused());
    harness
        .state_mut()
        .shell
        .receive(crate::age::reference_event()?);
    harness.run();
    assert!(harness.query_by_label_contains("Agricium").is_none());
    assert!(
        harness
            .state_mut()
            .shell
            .manual_mut()
            .take_command()
            .is_none()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn unavailable_and_empty_shop_results_remain_distinct_on_keyboard_retry() -> Result<(), String> {
    let mut harness = corrected()?;
    harness.state_mut().shell.receive(commodities()?);
    harness.run();
    for (outcome, message) in [
        (
            None,
            "Local shop reading is unavailable. Check the image manually.",
        ),
        (
            Some(Vec::new().into()),
            "No complete cards could be read reliably. Check the shop corners and try again.",
        ),
    ] {
        recovery::activate(&mut harness, PREVIEW);
        let ticket = harness
            .state_mut()
            .shell
            .take_shop_check()
            .unwrap()
            .ticket();
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::ShopChecked {
                ticket,
                rows: outcome,
            });
        harness.run();
        assert_eq!(
            harness.get_by_label(message).accesskit_node().live(),
            Live::Polite
        );
        assert!(harness.get_by_label(PREVIEW).is_focused());
        assert!(harness.state_mut().shell.take_shop_check().is_none());
    }
    Ok(())
}

#[test]
fn a_new_catalogue_and_edited_corners_reject_late_shop_replies() -> Result<(), String> {
    let mut harness = corrected()?;
    harness.state_mut().shell.receive(commodities()?);
    harness.run();
    recovery::activate(&mut harness, PREVIEW);
    let first = harness.state_mut().shell.take_shop_check().unwrap();
    harness.state_mut().shell.receive(commodities()?);
    harness.run();
    recovery::activate(&mut harness, PREVIEW);
    let next = harness.state_mut().shell.take_shop_check().unwrap();
    assert_ne!(first.ticket(), next.ticket());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket: first.ticket(),
            rows: None,
        });
    harness.run();
    harness.get_by_label("Reading the shop locally…");
    harness
        .get_by_role_and_label(egui::Role::TextInput, "Bottom of private header · Y")
        .focus();
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("1".into()));
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket: next.ticket(),
            rows: None,
        });
    harness.run();
    assert!(harness.query_by_label(PREVIEW).is_none());
    assert!(
        harness
            .query_by_label_contains("Local shop reading")
            .is_none()
    );
    assert!(harness.state_mut().shell.take_shop_check().is_none());
    Ok(())
}

#[test]
fn unconfirmed_shop_values_use_the_interface_language_and_preserve_zero() -> Result<(), String> {
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

    let mut harness = corrected()?;
    let de = tallyline_ui::api::Catalogue::german().unwrap();
    let shell = &mut harness.state_mut().shell;
    shell.receive(commodities()?);
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::HighContrast, false)
            .with_ui_language(UiLanguage::German),
    ));
    harness.run();
    let button = de.text("queue.shop_read");
    recovery::activate(&mut harness, button);
    let ticket = harness
        .state_mut()
        .shell
        .take_shop_check()
        .unwrap()
        .ticket();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket,
            rows: Some(
                vec![ShopPreviewRow {
                    side: None,
                    commodity: without_source(NameDecision::Unmatched),
                    price: without_source(Ok("9200.5".parse().unwrap())),
                    quantity: without_source(Ok("0".parse().unwrap())),
                    sizes: ShopField::default(),
                }]
                .into(),
            ),
        });
    harness.run();
    let expected = crate::translation::german(
        include_str!("../../../languages/de-DE/queue.ftl"),
        "queue-shop_row",
        &[
            ("name", de.text("queue.shop_unknown")),
            ("price", "9.200,5"),
            ("quantity", "0"),
            ("sizes", de.text("queue.shop_uncertain")),
        ],
    )
    .ok_or("missing shop reading")?;
    harness.get_by_label(&expected);
    harness.get_by_label(de.text("queue.shop_review"));
    let trigger = harness.get_by_label(button);
    assert!(trigger.is_focused());
    assert!(trigger.rect().top() >= 0. && trigger.rect().bottom() <= 320.);
    harness.key_press(egui::Key::Tab);
    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();
    let price = crate::translation::german(
        include_str!("../../../languages/de-DE/queue.ftl"),
        "queue-shop_price",
        &[("value", "9.200,5")],
    )
    .ok_or("missing price field")?;
    let field = harness.get_by_label(&price);
    assert!(field.is_focused());
    assert!(field.rect().left() >= 0. && field.rect().right() <= 400.);
    harness.get_by_label(de.text("queue.shop_missing"));
    assert!(
        harness
            .query_by_label(de.text("queue.shop_detail"))
            .is_none()
    );
    Ok(())
}

#[test]
fn a_new_correction_cannot_use_an_old_pair_even_with_the_current_ticket() -> Result<(), String> {
    let mut harness = corrected()?;
    harness.state_mut().shell.receive(commodities()?);
    harness.run();
    recovery::activate(&mut harness, PREVIEW);
    let first = harness.state_mut().shell.take_shop_check().ok_or("shop")?;
    let first_ticket = first.ticket();
    let old = first
        .read(&mut recovery::CorrectedShop("¤9,200/SCU"))
        .ok_or("reading")?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket: first_ticket,
            rows: None,
        });
    harness.run();
    recovery::activate(&mut harness, "Close and clear previews");
    search_and_correct(&mut harness, &recovery::raster()?, recovery::REIMPORT)?;
    recovery::activate(&mut harness, PREVIEW);
    let next = harness
        .state_mut()
        .shell
        .take_shop_check()
        .ok_or("new shop")?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket: next.ticket(),
            rows: Some(old),
        });
    harness.run();
    harness.get_by_label("Local shop reading is unavailable. Check the image manually.");
    assert!(
        harness
            .state_mut()
            .shell
            .take_shop_terminal_check()
            .is_none()
    );
    Ok(())
}
