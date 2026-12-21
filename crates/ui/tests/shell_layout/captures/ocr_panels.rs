// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Only the explicitly opened, currently selected masked page may be displayed.

#[path = "ocr_cards.rs"]
mod cards;
pub(super) use cards::originals;
#[path = "ocr_deviations.rs"]
mod deviations;
#[path = "ocr_findings.rs"]
mod findings;
#[path = "ocr_links.rs"]
mod links;
#[path = "ocr_size_links.rs"]
mod size_links;
#[path = "ocr_timing.rs"]
mod timing;
#[path = "ocr_versions.rs"]
mod versions;

use super::super::recovery::{activate, shop_paint};
use super::CommodityId;
use super::{capture_id, manual, page, saved, settings};
use crate::Fixture;
use egui::{Key, Rect, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tallyline_reporting::api::model::ReportId;
use tallyline_shared_kernel::api::model::ImageRaster;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, OcrPanelRequest};
use tallyline_workflows::api::model::{
    CardNumbers, FieldCandidate, FieldMatch, NameDecision, NumericReading, OcrCard, OcrDraft,
    OcrDraftError, OcrSource, PanelView, PriceToken, QuantityBoundary, QuantityToken, ShopChoice,
    ShopField, ShopPreviewRow, ShopRegion, Theme, UiLanguage,
};

fn open() -> Result<Harness<'static, Fixture>, String> {
    open_with(|_| Ok(()))
}

fn open_with(
    prepare: impl FnOnce(&mut OcrDraft) -> Result<(), String>,
) -> Result<Harness<'static, Fixture>, String> {
    let mut harness = crate::configured_shell(egui::vec2(800., 640.), Theme::HighContrast, 1.)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(settings(UiLanguage::English));
    shell.leave_settings();
    shell.receive(manual());
    let id = ReportId(31);
    shell.receive(BackgroundEvent::OcrDraftsLoaded(Ok(vec![id])));
    harness.run();
    activate(&mut harness, "Inspect OCR draft 31");
    let shell = &mut harness.state_mut().shell;
    let (ticket, _) = shell.take_ocr_request().ok_or("missing OCR read")?;
    let mut draft = saved(id)?;
    draft.pages.push(page(2)?);
    prepare(&mut draft)?;
    shell.receive(BackgroundEvent::OcrOpened {
        checked: tallyline_shared_kernel::api::model::Timestamp::from_seconds(4_612),
        ticket,
        result: Ok(draft),
    });
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    Ok(harness)
}

fn request(harness: &mut Harness<'_, Fixture>, label: &str) -> Result<OcrPanelRequest, String> {
    activate(harness, label);
    let shell = &mut harness.state_mut().shell;
    let request = shell
        .take_ocr_panel_request()
        .ok_or("missing page request")?;
    assert!(shell.take_ocr_panel_request().is_none());
    Ok(request)
}

fn reply(request: OcrPanelRequest) -> Result<BackgroundEvent, String> {
    Ok(BackgroundEvent::OcrPanelsOpened {
        request,
        result: Ok(Box::new(flat_panels()?)),
    })
}

pub(super) fn flat_panels() -> Result<PanelView, String> {
    Ok(PanelView {
        shop: ImageRaster::new(550, 300, vec![0xff12_3456; 550 * 300])
            .map_err(|error| format!("{error:?}"))?,
        location: ImageRaster::new(148, 50, vec![0xff45_6789; 148 * 50])
            .map_err(|error| format!("{error:?}"))?,
    })
}

#[test]
fn separate_previews_keep_their_own_zoom_and_leave_no_submission_command() -> Result<(), String> {
    let mut harness = open()?;
    let catalogue = Catalogue::english().unwrap();
    let shop = catalogue.text("attachment.shop_alt");
    assert!(harness.query_by_role_and_label(Role::Image, shop).is_none());
    let first = request(&mut harness, "Show masked page 1")?;
    assert_eq!(first.key.report, ReportId(31));
    assert_eq!(first.key.capture, capture_id(1));
    harness.state_mut().shell.receive(reply(first)?);
    harness.run();
    let viewport = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400., 320.));
    crate::terminal_panels::inspect_shop(&mut harness, &catalogue, viewport)?;
    activate(&mut harness, "Next source page");
    assert!(harness.query_by_role_and_label(Role::Image, shop).is_none());
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    let second = request(&mut harness, "Show masked page 2")?;
    assert_eq!(second.key.capture, capture_id(2));
    harness.state_mut().shell.receive(reply(second)?);
    harness.run();
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Image, shop)
            .rect()
            .size(),
        egui::vec2(550., 300.)
    );
    activate(&mut harness, "Hide masked page 2");
    assert!(harness.query_by_role_and_label(Role::Image, shop).is_none());
    let shell = &mut harness.state_mut().shell;
    assert!(shell.manual_mut().take_command().is_none());
    assert!(shell.take_submission_command().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn failed_late_or_mismatched_page_reads_leave_the_fields_available() -> Result<(), String> {
    let mut harness = open()?;
    let first = request(&mut harness, "Show masked page 1")?;
    activate(&mut harness, "Next source page");
    activate(&mut harness, "Show masked page 2");
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_panel_request().is_none());
    shell.receive(reply(first)?);
    let second = shell.take_ocr_panel_request().ok_or("latest page")?;
    shell.receive(reply(first)?);
    shell.receive(reply(OcrPanelRequest {
        key: first.key,
        ..second
    })?);
    shell.receive(BackgroundEvent::OcrPanelsOpened {
        request: second,
        result: Err(OcrDraftError::Invalid),
    });
    shell.receive(settings(UiLanguage::German));
    harness.run();
    let catalogue = Catalogue::german().map_err(|error| error.to_string())?;
    harness.get_by_label(catalogue.text("home.ocr_missing_source"));
    harness.get_by_label("Bestand · 0 SCU");
    let shop = catalogue.text("attachment.shop_alt");
    assert!(harness.query_by_role_and_label(Role::Image, shop).is_none());
    let retry = request(&mut harness, "Maskierte Seite 2 erneut laden")?;
    assert_ne!(retry.ticket, second.ticket);
    let shell = &mut harness.state_mut().shell;
    shell.receive(reply(second)?);
    shell.show_settings();
    shell.leave_settings();
    shell.receive(reply(retry)?);
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Image, shop).is_none());
    let open = "Maskierte Seite 2 anzeigen";
    harness.get_by_role_and_label(Role::Button, open).focus();
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, open);
    crate::control_paint::assert_focused_visible(&harness, &button, open)?;
    harness.key_press(Key::Enter);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let pending = shell
        .take_ocr_panel_request()
        .ok_or("missing page request")?;
    shell.receive(reply(retry)?);
    harness.run();
    harness.get_by_label(catalogue.text("home.ocr_loading_source"));
    let close = crate::translation::german(
        include_str!("../../../languages/de-DE/home.ftl"),
        "home-ocr_close",
        &[("report", "31")],
    )
    .ok_or("missing German close action")?;
    activate(&mut harness, &close);
    harness.state_mut().shell.receive(reply(pending)?);
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Image, shop).is_none());
    Ok(())
}

fn literal<T>(value: T) -> NumericReading<T> {
    NumericReading::Candidates {
        raw: Some(value),
        substituted: None,
        confusable_positions: Vec::new(),
    }
}

fn with_fields(draft: &mut OcrDraft) -> Result<(), String> {
    let id = CommodityId(42);
    let choices = draft.choices.get_mut(&id).ok_or("row")?;
    let price = choices.price.as_mut().ok_or("price")?;
    let stock = choices.stock.ok_or("stock")?;
    price.source = stock.source;
    let corners = [[450., 97.], [540., 97.], [540., 111.], [450., 111.]];
    let quantity = ShopRegion::new(corners, Some(7), [550, 300]).ok_or("stock region")?;
    let amount = ShopRegion::new(shop_paint::PRICE, None, [550, 300]).ok_or("price region")?;
    draft.pages.first_mut().ok_or("page")?.cards.push(OcrCard {
        index: 2,
        row: ShopPreviewRow {
            side: Some(super::TradeSide::Buy),
            commodity: ShopField {
                value: NameDecision::Unique(id),
                regions: Vec::new(),
            },
            price: ShopField {
                value: Ok(price.value),
                regions: vec![amount],
            },
            quantity: ShopField {
                value: Ok(stock.value),
                regions: vec![quantity],
            },
            sizes: ShopField::default(),
        },
        choice: ShopChoice::Pending,
        numbers: CardNumbers {
            card_index: 2,
            price: FieldMatch::Single(FieldCandidate {
                line: 4,
                corners: shop_paint::PRICE,
                reading: PriceToken::AsRead(literal(price.value)),
            }),
            quantity: FieldMatch::Single(FieldCandidate {
                line: 3,
                corners,
                reading: QuantityToken {
                    reading: literal(stock.value),
                    boundary: QuantityBoundary::Intact,
                },
            }),
        },
    });
    let other = draft
        .choices
        .get_mut(&CommodityId(43))
        .ok_or("second row")?;
    other.sources = vec![OcrSource {
        capture: capture_id(2),
        card: 0,
    }];
    Ok(())
}

#[test]
fn saved_evidence_uses_the_open_page_and_the_original_card_index() -> Result<(), String> {
    let mut harness = open_with(with_fields)?;
    let price = "Price · 2,700.5 aUEC/SCU";
    let stock = "Stock · 0 SCU";
    harness.get_by_label(stock).focus();
    harness.run();
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    let first = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(first)?);
    harness.run();
    shop_paint::check_fields(&mut harness, price, stock)?;
    activate(&mut harness, "Next source page");
    let second = request(&mut harness, "Show masked page 2")?;
    harness.state_mut().shell.receive(reply(second)?);
    harness.run();
    harness.get_by_label(stock).focus();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Image, "Field detail")
            .is_none()
    );
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    assert!(
        harness
            .state_mut()
            .shell
            .take_submission_command()
            .is_none()
    );
    Ok(())
}

#[test]
fn first_screen_occurrence_precedes_commodity_id_and_typed_values_have_no_crop()
-> Result<(), String> {
    let mut harness = open_with(|draft| {
        with_fields(draft)?;
        let mut choices = draft.choices.remove(&CommodityId(42)).ok_or("first row")?;
        choices.price.as_mut().ok_or("price")?.source = None;
        let id = CommodityId(77);
        draft
            .pages
            .first_mut()
            .and_then(|page| page.cards.first_mut())
            .ok_or("card")?
            .row
            .commodity
            .value = NameDecision::Unique(id);
        draft.choices.insert(id, choices);
        Ok(())
    })?;
    harness.get_by_label("Stock · 0 SCU");
    let first = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(first)?);
    harness.run();
    harness.get_by_label("Stock · 0 SCU").focus();
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Field detail");
    harness.get_by_label("Price · 2,700.5 aUEC/SCU").focus();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Image, "Field detail")
            .is_none()
    );
    activate(&mut harness, "Next commodity");
    assert!(harness.query_by_label("Stock · 0 SCU").is_none());
    Ok(())
}

#[test]
fn the_keyboard_can_zoom_the_price_and_return_without_switching_to_stock() -> Result<(), String> {
    let mut harness = open_with(with_fields)?;
    let first = request(&mut harness, "Show masked page 1")?;
    harness.state_mut().shell.receive(reply(first)?);
    harness.run();
    let price = "Price · 2,700.5 aUEC/SCU";
    let back = "Back to field";
    harness.get_by_label(price).focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    crate::control_paint::assert_focused_visible(
        &harness,
        &harness.get_by_role_and_label(Role::Button, back),
        back,
    )?;
    let width = |harness: &Harness<'_, Fixture>| {
        harness
            .get_by_role_and_label(Role::Image, "Field detail")
            .rect()
            .width()
    };
    let before = width(&harness);
    harness.key_press(Key::Tab);
    harness.run();
    let enlarge = harness.get_by_role_and_label(Role::Button, "Enlarge detail");
    assert!(enlarge.is_focused());
    harness.key_press(Key::Space);
    harness.run();
    assert!(width(&harness) > before);
    harness.get_by_label_contains("Text height is unclear");
    activate(&mut harness, back);
    crate::control_paint::assert_focused_visible(
        &harness,
        &harness.get_by_role_and_label(Role::Button, price),
        price,
    )?;
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}
