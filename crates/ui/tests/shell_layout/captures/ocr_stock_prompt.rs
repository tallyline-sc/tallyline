// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stock review keeps the selected source and the manual origin distinct.

use super::super::{UiLanguage, reply, settings};
use super::{
    NOW, Result, STOCK, activate, check, open_with, references_with_stock, reviewing, with_fields,
};
use egui::Key;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::CommodityId;
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};
use tallyline_workflows::api::model::{OcrDecision, OcrDraftError, OcrField};

#[test]
fn zero_stock_approval_uses_its_own_image_and_never_approves_the_major_price() -> Result<()> {
    let mut harness = reviewing()?;
    harness
        .state_mut()
        .shell
        .receive(references_with_stock("1000", "120")?);
    harness.run();
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    let trigger = "Confirm stock for commodity 42";
    harness.get_by_label("Confirm price for commodity 42");
    activate(&mut harness, trigger);
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_ocr_decision().is_none());
    let source = shell
        .take_ocr_panel_request()
        .ok_or("masked stock source")?;
    shell.receive(reply(source)?);
    harness.run();
    harness.get_by_label("Confirm this exact value");
    harness.get_by_label("Stock · commodity 42");
    harness.get_by_label("0 SCU");
    assert!(harness.get_by_label("Cancel").is_focused());
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.get_by_label(trigger).is_focused());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    activate(&mut harness, trigger);
    activate(&mut harness, "Approve this exact value");
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_decision().ok_or("approval")?;
    assert!(matches!(
        request.decision(),
        OcrDecision::ConfirmStock { shown, .. }
            if shown.row() == CommodityId(42) && shown.reference() == Some("120".parse()?)
    ));
    assert!(shell.take_ocr_decision().is_none());
    harness.run();
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(STOCK), STOCK)?;
    harness.get_by_label("Saving stock confirmation…");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDecisionSaved {
            ticket: request.ticket,
            checked: NOW,
            result: Err(OcrDraftError::Conflict),
        });
    harness.run();
    let failure = harness.get_by_label(
        "Could not save the stock confirmation for commodity 42. Check the latest comparison.",
    );
    assert_eq!(
        failure.accesskit_node().live(),
        egui::accesskit::Live::Polite
    );
    Ok(())
}

#[test]
fn german_typed_stock_needs_no_image_and_announces_the_failed_save() -> Result<()> {
    let mut harness = open_with(|draft| {
        with_fields(draft)?;
        draft.choices.get_mut(&CommodityId(42)).ok_or("row")?.stock = Some(OcrField {
            value: "1".parse().map_err(|error| format!("{error:?}"))?,
            source: None,
        });
        Ok(())
    })?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(settings(UiLanguage::German));
    shell.receive(BackgroundEvent::GameWitnessLoaded(
        GameWitnessView::default(),
    ));
    shell.receive(references_with_stock("1000", "120")?);
    harness.run();
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    let de = |key| {
        crate::translation::german(
            include_str!("../../../languages/de-DE/review.ftl"),
            key,
            &[("commodity", "42")],
        )
        .ok_or("missing translation")
    };
    let trigger = format!("{} 42", de("review-confirm_stock")?);
    activate(&mut harness, &trigger);
    assert!(harness.state_mut().shell.take_ocr_panel_request().is_none());
    harness.get_by_label(&de("review-confirm_title")?);
    harness.get_by_label(&format!("{} 42", de("review-stock")?));
    harness.get_by_label("1 SCU");
    assert!(harness.get_by_label(&de("review-cancel")?).is_focused());
    activate(&mut harness, &de("review-approve")?);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_ocr_decision().ok_or("stock decision")?;
    assert!(matches!(
        request.decision(),
        OcrDecision::ConfirmStock { .. }
    ));
    harness.run();
    harness.get_by_label(&de("review-saving_stock")?);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDecisionSaved {
            ticket: request.ticket,
            checked: NOW,
            result: Err(OcrDraftError::Conflict),
        });
    harness.run();
    let message = de("review-stock_save_failed")?;
    let failure = harness.get_by_label(&message);
    assert_eq!(
        failure.accesskit_node().live(),
        egui::accesskit::Live::Polite
    );
    Ok(())
}
