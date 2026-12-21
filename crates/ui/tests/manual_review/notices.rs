// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive changes to required manual decisions.

#[path = "../resources/translation.rs"]
mod translation;

use super::support;
use egui::accesskit::Live;
use egui_kittest::kittest::{NodeT, Queryable};
use std::error::Error;
use tallyline_reference_data::api::model::{ReferenceSnapshot, UexEnvironment};
use tallyline_reporting::api::model::ManualReview;
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::{BackgroundEvent, ManualCommand, ManualReviewAction};
use tallyline_ui::api::{Catalogue, ShellState};

fn german_notice(id: &str) -> Result<String, Box<dyn Error>> {
    translation::german(
        include_str!("../../languages/de-DE/review.ftl"),
        id,
        &[("commodity", "42")],
    )
    .ok_or_else(|| format!("Missing German notice {id}").into())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_16_r_ui_17a_q_tree__new_price_decisions_are_polite_and_leave_typing_in_place()
-> Result<(), Box<dyn Error>> {
    let (review, initial, changed) = price_change()?;
    let german_price = german_notice("review-new_price")?;
    let german_status = german_notice("review-new_status")?;
    for (catalogue, price, status) in [
        (
            Catalogue::english()?,
            "The price for commodity 42 needs confirmation. Press F8 to review.",
            "The status for commodity 42 needs confirmation. Press F8 to review.",
        ),
        (
            Catalogue::german()?,
            german_price.as_str(),
            german_status.as_str(),
        ),
    ] {
        let mut harness = support::reviewed_editor(&catalogue, &review, &initial)?;
        assert!(harness.query_by_label(price).is_none());
        assert!(harness.query_by_label(status).is_none());
        let search = catalogue.text("manual.add_search");
        harness.get_by_label(search).focus();
        harness.run();
        assert!(harness.get_by_label(search).is_focused());
        harness.get_by_label(search).type_text("Or");
        harness.run();
        let mut report = review.report().clone();
        let mut notice_id = None;
        for (snapshot, needed) in [(&changed, true), (&changed, true), (&initial, false)] {
            publish(harness.state_mut(), snapshot.clone())?;
            harness.run();
            if let Some(command) = harness.state_mut().manual_mut().take_command() {
                let ManualCommand::Review(request) = command else {
                    return Err("unexpected edit during reassessment".into());
                };
                assert_eq!(request.action, ManualReviewAction::Reassess);
                assert_eq!(request.expected, report.version());
                let field = harness.get_by_label(search);
                assert!(field.is_focused());
                if needed {
                    field.type_text("bit");
                    harness.run();
                }
                let updated = support::review_report(report, &request.snapshot)?;
                report = updated.report().clone();
                harness
                    .state_mut()
                    .receive(BackgroundEvent::ReportReviewed {
                        expected: request.expected,
                        review: updated.into(),
                        snapshot: request.snapshot,
                    });
                harness.run();
            }
            let field = harness.get_by_label(search);
            assert!(field.is_focused());
            assert_eq!(field.value().as_deref(), Some("Orbit"));
            assert!(!harness.state().dialogs().manual_confirmation_open());
            assert!(harness.query_by_label(status).is_none());
            if needed {
                let notice = harness.get_by_label(price);
                let node = notice.accesskit_node();
                assert_eq!(node.live(), Live::Polite);
                assert_eq!(*notice_id.get_or_insert(node.id()), node.id());
            } else {
                assert!(harness.query_by_label(price).is_none());
            }
        }
    }
    Ok(())
}

fn price_change() -> Result<(ManualReview, ReferenceSnapshot, ReferenceSnapshot), Box<dyn Error>> {
    let (review, initial) = support::review_prices("100", "100")?;
    let (_, changed) = support::review_prices("100", "50")?;
    Ok((review, initial, changed))
}

fn publish(shell: &mut ShellState, live: ReferenceSnapshot) -> Result<(), Box<dyn Error>> {
    shell.receive(BackgroundEvent::ReferenceUpdated {
        live,
        ptu: support::empty_snapshot(UexEnvironment::Ptu)?,
        observed_at: Timestamp::from_seconds(1100),
    });
    Ok(())
}

#[test]
fn a_superseded_decision_is_never_announced_even_if_its_review_was_committed()
-> Result<(), Box<dyn Error>> {
    let (review, initial, changed) = price_change()?;
    let catalogue = Catalogue::english()?;
    let mut harness = support::reviewed_editor(&catalogue, &review, &initial)?;
    publish(harness.state_mut(), changed)?;
    harness.run();
    let Some(ManualCommand::Review(request)) = harness.state_mut().manual_mut().take_command()
    else {
        return Err("missing reassessment".into());
    };
    assert_eq!(request.action, ManualReviewAction::Reassess);
    let stale = support::execute(&review, &request)?;
    let version = stale.report().version();
    publish(harness.state_mut(), initial.clone())?;
    harness
        .state_mut()
        .receive(BackgroundEvent::ReportReviewed {
            expected: request.expected,
            review: stale.into(),
            snapshot: request.snapshot,
        });
    harness.run();
    let message = "The price for commodity 42 needs confirmation. Press F8 to review.";
    assert!(harness.query_by_label(message).is_none());
    let Some(ManualCommand::Review(latest)) = harness.state_mut().manual_mut().take_command()
    else {
        return Err("missing replacement reassessment".into());
    };
    assert_eq!(latest.expected, version);
    assert_eq!(latest.snapshot, initial);
    let fresh = support::review_report(
        harness
            .state()
            .manual()
            .selected()
            .ok_or("missing Draft")?
            .clone(),
        &latest.snapshot,
    )?;
    harness
        .state_mut()
        .receive(BackgroundEvent::ReportReviewed {
            expected: latest.expected,
            review: fresh.into(),
            snapshot: latest.snapshot,
        });
    harness.run();
    assert!(harness.query_by_label(message).is_none());
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    Ok(())
}

#[test]
fn returning_to_the_previous_reference_before_paint_leaves_f8_usable() -> Result<(), Box<dyn Error>>
{
    let (review, initial) = support::review()?;
    let catalogue = Catalogue::english()?;
    let mut harness = support::reviewed_editor(&catalogue, &review, &initial)?;
    publish(
        harness.state_mut(),
        support::empty_snapshot(UexEnvironment::Live)?,
    )?;
    publish(harness.state_mut(), initial)?;
    harness.run();
    if let Some(ManualCommand::Review(request)) = harness.state_mut().manual_mut().take_command() {
        assert_eq!(request.action, ManualReviewAction::Reassess);
        harness
            .state_mut()
            .receive(BackgroundEvent::ReportReviewed {
                expected: request.expected,
                review: support::execute(&review, &request)?.into(),
                snapshot: request.snapshot,
            });
        harness.run();
    }
    harness.key_press(egui::Key::F8);
    harness.run();
    let Some(ManualCommand::Review(command)) = harness.state_mut().manual_mut().take_command()
    else {
        return Err("F8 left the editor waiting without a review".into());
    };
    assert!(matches!(command.action, ManualReviewAction::Focus(_)));
    assert!(!harness.state().dialogs().manual_confirmation_open());
    Ok(())
}

#[test]
fn an_active_price_can_still_be_edited_when_fresh_references_arrive() -> Result<(), Box<dyn Error>>
{
    let (review, initial, changed) = price_change()?;
    for catalogue in [Catalogue::english()?, Catalogue::german()?] {
        let mut harness = support::reviewed_editor(&catalogue, &review, &initial)?;
        let price = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
        harness
            .get_by_role_and_label(egui::Role::TextInput, &price)
            .focus();
        harness.run();
        publish(harness.state_mut(), changed.clone())?;
        harness.run();
        let field = harness.get_by_role_and_label(egui::Role::TextInput, &price);
        assert!(field.is_focused());
        assert!(!field.accesskit_node().is_read_only_or_disabled());
        field.set_text_value_accesskit("228");
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        let Some(ManualCommand::Edit {
            id,
            expected,
            edits,
            snapshot,
            ..
        }) = harness.state_mut().manual_mut().take_command()
        else {
            return Err("missing explicit edit".into());
        };
        assert_eq!(
            (id, expected),
            (review.report().id(), review.report().version())
        );
        assert_eq!(snapshot, changed);
        let row = review.report().rows().first().ok_or("missing price")?;
        assert_eq!(
            edits,
            [tallyline_reporting::api::ManualEdit::Price(
                row.id(),
                Some("228".parse()?)
            )]
        );
        assert!(!harness.state().dialogs().manual_confirmation_open());
    }
    Ok(())
}

#[test]
fn simultaneous_stock_and_status_decisions_have_distinct_notices() -> Result<(), Box<dyn Error>> {
    let (review, changed) = support::review_prices("100", "100")?;
    let initial = support::empty_snapshot(UexEnvironment::Live)?;
    let mut report = review.report().clone();
    let row = report.rows().first().ok_or("missing commodity")?.id();
    report.set_stock(row, Some("100".parse()?))?;
    let review = support::review_report(report, &initial)?;
    assert!(review.confirmation_fields().is_empty());
    let german_stock = german_notice("review-new_stock")?;
    let german_status = german_notice("review-new_status")?;
    for (catalogue, stock, status) in [
        (
            Catalogue::english()?,
            "The stock for commodity 42 needs confirmation. Press F8 to review.",
            "The status for commodity 42 needs confirmation. Press F8 to review.",
        ),
        (
            Catalogue::german()?,
            german_stock.as_str(),
            german_status.as_str(),
        ),
    ] {
        let mut harness = support::reviewed_editor(&catalogue, &review, &initial)?;
        publish(harness.state_mut(), changed.clone())?;
        harness.run();
        let Some(ManualCommand::Review(command)) = harness.state_mut().manual_mut().take_command()
        else {
            return Err("missing reassessment".into());
        };
        let updated = support::execute(&review, &command)?;
        assert_eq!(updated.confirmation_fields().len(), 2);
        harness
            .state_mut()
            .receive(BackgroundEvent::ReportReviewed {
                expected: command.expected,
                review: updated.into(),
                snapshot: command.snapshot,
            });
        harness.run();
        let quantity = harness.get_by_label(stock);
        let level = harness.get_by_label(status);
        assert_ne!(quantity.accesskit_node().id(), level.accesskit_node().id());
        for notice in [quantity, level] {
            assert_eq!(notice.accesskit_node().live(), Live::Polite);
        }
        harness.key_press(egui::Key::F8);
        harness.run();
        assert!(
            harness
                .get_by_label(&format!("{} 42", catalogue.text("review.confirm_stock")))
                .is_focused()
        );
        assert!(!harness.state().dialogs().manual_confirmation_open());
    }
    Ok(())
}
