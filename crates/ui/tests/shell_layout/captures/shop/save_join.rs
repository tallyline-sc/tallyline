// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Choosing a saved destination from the queue at double zoom.

use super::{SAVE, SEPARATE, activate, comparison, request};
use crate::captures::ocr;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::{CommodityId, ReportId};
use tallyline_ui::api::model::{BackgroundEvent, OcrSaveAction, OcrSaveOutcome};
use tallyline_workflows::api::model::{
    AppSettings, IncomingPages, OcrDraft, OcrMergePlan, OcrSide, Theme, UiLanguage,
};

const TARGET: &str = "Compare with draft 9";
const JOIN: &str = "Add images to draft 9";

fn proposal(id: ReportId) -> Result<OcrMergePlan<IncomingPages>, String> {
    let saved = ocr::saved(id)?;
    let mut other = ocr::saved_page(id, 2)?;
    let row = other.choices.get_mut(&CommodityId(42)).ok_or("row")?;
    row.price.as_mut().ok_or("price")?.value = "9300".parse().map_err(|_| "price")?;
    let incoming = OcrDraft {
        id: IncomingPages,
        key: other.key,
        review: other.review,
        observed_at: other.observed_at,
        created_at: other.created_at,
        pages: other.pages,
        choices: other.choices,
        findings: other.findings,
    };
    OcrMergePlan::incoming(&saved, &incoming).map_err(|e| format!("{e:?}"))
}

#[test]
fn keyboard_join_preserves_the_field_decision_across_languages_and_waits_for_commit()
-> Result<(), String> {
    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    activate(&mut harness, SAVE);
    let shell = &mut harness.state_mut().shell;
    let first = shell.take_ocr_save().ok_or("save")?;
    let id = ReportId(9);
    shell.receive(BackgroundEvent::OcrSaved {
        ticket: first.ticket(),
        result: Ok(OcrSaveOutcome::Choose(vec![ReportId(3), id])),
    });
    harness.run();
    harness.get_by_label(SEPARATE);
    activate(&mut harness, TARGET);
    let shell = &mut harness.state_mut().shell;
    let check = shell.take_ocr_save().ok_or("compare")?;
    assert!(
        matches!(check.action(), OcrSaveAction::Compare{ticket, target} if *ticket == first.ticket() && *target == id)
    );
    shell.receive(BackgroundEvent::OcrSaved {
        ticket: check.ticket(),
        result: Ok(OcrSaveOutcome::Review(proposal(id)?)),
    });
    harness.run();
    assert!(harness.get_by_label("Use value from draft 9").is_focused());
    harness.get_by_label("Draft 9 · Price · 2,700.5 aUEC/SCU");
    harness.get_by_label("Queue · Price · 9,300 aUEC/SCU");
    assert!(harness.query_by_label(JOIN).is_none());
    assert!(
        harness
            .get_by_label("Review merge")
            .accesskit_node()
            .data()
            .is_disabled()
    );
    activate(&mut harness, "Use queue value");
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let german = tallyline_ui::api::Catalogue::german().map_err(|e| e.to_string())?;
    harness.get_by_label(german.text("queue.join_selected"));
    activate(&mut harness, german.text("home.ocr_combine_review"));
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::English),
        ));
    harness.run();
    assert!(harness.get_by_label("Back to differences").is_focused());
    activate(&mut harness, "Back to differences");
    activate(&mut harness, "Use value from draft 9");
    activate(&mut harness, "Review merge");
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    activate(&mut harness, JOIN);
    let shell = &mut harness.state_mut().shell;
    let join = shell.take_ocr_save().ok_or("join")?;
    assert!(
        matches!(join.action(), OcrSaveAction::Join {ticket, plan} if *ticket == check.ticket() && plan.side(0) == Some(OcrSide::Current))
    );
    assert!(shell.take_ocr_save().is_none());
    shell.receive(BackgroundEvent::OcrSaved {
        ticket: check.ticket(),
        result: Ok(OcrSaveOutcome::Joined(id)),
    });
    harness.run();
    harness.get_by_label(super::HEADING);
    assert!(harness.get_by_label(JOIN).is_focused());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrSaved {
            ticket: join.ticket(),
            result: Ok(OcrSaveOutcome::Joined(id)),
        });
    harness.run();
    harness.get_by_label("Images added to draft 9. Review it on Home.");
    assert!(harness.query_by_label(super::HEADING).is_none());
    assert!(harness.get_by_label("Queue and history").is_focused());
    assert!(harness.state().commands.is_empty());
    Ok(())
}
