// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Price comparisons and exact confirmation in the accessible editor.

use super::support;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_reference_data::api::model::{ReferenceSnapshot, UexEnvironment};
use tallyline_reporting::api::model::{ManualReview, ReviewField};
use tallyline_shared_kernel::api::model::{CommodityId, RowId, Timestamp};
use tallyline_ui::api::model::{BackgroundEvent, ManualCommand, ManualReviewAction};
use tallyline_ui::api::{Catalogue, ShellState};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_10_q_manual_r_ui_11_q_manual_r_ui_12_q_manual_r_ui_16_r_ui_17a_q_tree__manual_editor_passively_requests_review_and_keyboard_confirmation_is_explicit()
-> Result<(), Box<dyn std::error::Error>> {
    for catalogue in [Catalogue::english()?, Catalogue::german()?] {
        for outcome in [Approval::Continue, Approval::Moved, Approval::Refresh] {
            keyboard_confirmation(&catalogue, outcome)?;
        }
    }
    Ok(())
}

fn reviewed_editor(
    catalogue: &Catalogue,
    review: &ManualReview,
    snapshot: &ReferenceSnapshot,
) -> Result<egui_kittest::Harness<'static, ShellState>, Box<dyn std::error::Error>> {
    let report = review.report();
    let mut shell = ShellState::default();
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report.clone()],
        selected: Some(report.id()),
    });
    shell.receive(BackgroundEvent::ReferenceUpdated {
        live: snapshot.clone(),
        ptu: support::empty_snapshot(UexEnvironment::Ptu)?,
        observed_at: Timestamp::from_seconds(1000),
    });
    let mut harness = support::localised_harness(shell, catalogue.clone())?;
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

fn comparison(harness: &egui_kittest::Harness<'_, ShellState>, field: &str) -> Option<String> {
    harness
        .get_by_role_and_label(egui::Role::TextInput, field)
        .accesskit_node()
        .data()
        .description()
        .map(str::to_owned)
}

#[test]
fn price_descriptions_only_include_displayed_average_differences()
-> Result<(), Box<dyn std::error::Error>> {
    for catalogue in [Catalogue::english()?, Catalogue::german()?] {
        let price = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
        for (value, major) in [("101", false), ("200", true)] {
            let (review, snapshot) = support::average(value)?;
            let harness = reviewed_editor(&catalogue, &review, &snapshot)?;
            let description = comparison(&harness, &price).ok_or("Missing average")?;
            assert!(description.contains(catalogue.text("review.average")));
            assert!(!description.contains(catalogue.text("review.age")));
            assert_eq!(
                description.contains(catalogue.text("review.no_terminal")),
                !major
            );
            assert_eq!(
                description.contains(catalogue.text("review.difference")),
                major
            );
        }
    }
    Ok(())
}

#[test]
fn accepted_prices_have_their_own_source_in_the_field_review_and_dialog()
-> Result<(), Box<dyn std::error::Error>> {
    use tallyline_reference_data::api::model::{
        AcceptedLocalPrior, AcceptedPriorContext, PriorValues,
    };
    use tallyline_reporting::api::model::ReportId;
    use tallyline_shared_kernel::api::model::SubmissionJobId;

    let (review, snapshot) = support::review()?;
    let report = review.report();
    let local = AcceptedLocalPrior::new(
        std::sync::Arc::new(AcceptedPriorContext {
            report: ReportId(9),
            report_version: 10,
            submission: SubmissionJobId(3),
            environment: UexEnvironment::Live,
            terminal: report.key().terminal(),
            side: report.key().side(),
            game_version: "4.10.2".to_owned(),
            observed_at: Timestamp::from_seconds(950),
            accepted_at: Timestamp::from_seconds(975),
        }),
        CommodityId(42),
        PriorValues {
            price: "135".parse()?,
            stock: "17".parse()?,
            status: std::num::NonZeroU8::new(4),
            container_sizes: vec![],
        },
    )?;
    let snapshot = snapshot.with_local_priors(&[local])?;
    let review = support::review_report(report.clone(), &snapshot)?;
    for (catalogue, source) in [
        (Catalogue::english()?, "Your accepted report"),
        (Catalogue::german()?, "Deine angenommene Meldung"),
    ] {
        let mut harness = reviewed_editor(&catalogue, &review, &snapshot)?;
        let price = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
        let accepted = format!("{source}: 135");
        let remote = format!("{}: 100", catalogue.text("manual.reference"));
        let description = comparison(&harness, &price).ok_or("Missing accepted price")?;
        assert!(description.contains(&accepted), "{description}");
        assert!(!description.contains(catalogue.text("manual.reference")));
        let drawn = |output: &egui::FullOutput, prefix: &str| {
            output.shapes.iter().filter(|shape| matches!(
                &shape.shape, egui::Shape::Text(text) if text.galley.job.text.starts_with(prefix)
            )).count()
        };
        assert_eq!(drawn(harness.output(), &remote), 1);
        assert_eq!(drawn(harness.output(), &accepted), 1);
        harness
            .get_by_label(&format!("{} 42", catalogue.text("review.confirm_price")))
            .click();
        harness.run();
        assert!(harness.state().dialogs().manual_confirmation_open());
        assert_eq!(drawn(harness.output(), &accepted), 2);
    }
    Ok(())
}

enum Approval {
    Continue,
    Moved,
    Refresh,
}

fn keyboard_confirmation(
    catalogue: &Catalogue,
    outcome: Approval,
) -> Result<(), Box<dyn std::error::Error>> {
    let (review, snapshot) = support::review()?;
    let mut report = review.report().clone();
    let second = report.add_commodity(CommodityId(43))?;
    report.set_price(second, Some("321".parse()?))?;
    let review = support::review_report(report, &snapshot)?;
    let row = review
        .report()
        .rows()
        .first()
        .ok_or("Missing test row")?
        .id();
    let mut harness = reviewed_editor(catalogue, &review, &snapshot)?;
    let price = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
    let other = format!("{} 43 (aUEC/SCU)", catalogue.text("manual.price_for"));
    let initial = comparison(&harness, &price).ok_or("Missing price comparison")?;
    let unrelated = comparison(&harness, &other).ok_or("Missing second price description")?;
    assert_eq!(unrelated, catalogue.text("manual.no_reference"));
    for label in [
        "review.required",
        "manual.reference",
        "review.age",
        "review.major",
        "review.difference",
        "review.per_scu",
    ] {
        assert!(
            initial.contains(catalogue.text(label)),
            "{label} missing from {initial}"
        );
    }
    assert!(initial.contains("100"));
    let input = harness.get_by_role_and_label(egui::Role::TextInput, &price);
    input.focus();
    harness.run();
    harness
        .get_by_role_and_label(egui::Role::TextInput, &price)
        .set_text_value_accesskit("228");
    harness.run();
    assert!(harness.state().manual().review().is_none());
    assert_eq!(comparison(&harness, &price), None);
    assert_eq!(comparison(&harness, &other), None);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(
        harness.state().manual().review().map(|r| r.report()),
        Some(review.report())
    );
    assert_eq!(comparison(&harness, &price), Some(initial));
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    harness.key_press(egui::Key::F8);
    harness.run();
    let Some(ManualCommand::Review(focus)) = harness.state_mut().manual_mut().take_command() else {
        return Err("expected durable keyboard focus".into());
    };
    assert_eq!(
        focus.action,
        ManualReviewAction::Focus(ReviewField::Price(row))
    );
    let focused = support::execute(&review, &focus)?;
    harness
        .state_mut()
        .receive(BackgroundEvent::ReportReviewed {
            expected: focus.expected,
            review: focused.clone().into(),
            snapshot: snapshot.clone(),
        });
    harness.run();
    let trigger = format!("{} 42", catalogue.text("review.confirm_price"));
    let origin = harness
        .ctx
        .memory(|memory| memory.focused())
        .ok_or("Missing review button")?;
    for cancel in [egui::Key::Escape, egui::Key::Enter] {
        assert!(harness.get_by_label(&trigger).is_focused());
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert!(harness.state().dialogs().manual_confirmation_open());
        assert!(
            harness
                .get_by_label(catalogue.text("review.cancel"))
                .is_focused()
        );
        harness.key_press(cancel);
        harness.run();
        assert!(!harness.state().dialogs().manual_confirmation_open());
        assert_eq!(harness.ctx.memory(|memory| memory.focused()), Some(origin));
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    }
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(harness.state().dialogs().manual_confirmation_open());
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    harness.key_press(egui::Key::F8);
    harness.run();
    assert!(harness.state().dialogs().manual_confirmation_open());
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    assert!(
        harness
            .get_by_label(catalogue.text("review.cancel"))
            .is_focused()
    );
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.run();
    assert!(
        harness
            .get_by_label(catalogue.text("review.approve"))
            .is_focused()
    );
    if matches!(outcome, Approval::Refresh) {
        harness
            .state_mut()
            .receive(BackgroundEvent::ReferenceUpdated {
                live: support::empty_snapshot(UexEnvironment::Live)?,
                ptu: support::empty_snapshot(UexEnvironment::Ptu)?,
                observed_at: Timestamp::from_seconds(1100),
            });
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert_eq!(comparison(&harness, &price), None);
        assert!(!harness.state().dialogs().manual_confirmation_open());
        assert!(matches!(harness.state_mut().manual_mut().take_command(),
            Some(ManualCommand::Review(request)) if request.action == ManualReviewAction::Reassess
        ));
        assert!(harness.state_mut().manual_mut().take_command().is_none());
        return Ok(());
    }
    harness.key_press(egui::Key::Enter);
    harness.run();
    let Some(ManualCommand::Review(approval)) = harness.state_mut().manual_mut().take_command()
    else {
        return Err("expected explicit exact-value approval".into());
    };
    assert_eq!(
        approval.action,
        ManualReviewAction::Confirm(ReviewField::Price(row))
    );
    let expected = approval.expected;
    let approved = support::execute(&focused, &approval)?;
    let alternate = catalogue.text("manual.new");
    if matches!(outcome, Approval::Moved) {
        harness.get_by_label(alternate).focus();
        harness.run();
        assert!(harness.get_by_label(alternate).is_focused());
    }
    harness
        .state_mut()
        .receive(BackgroundEvent::ReportReviewed {
            expected,
            review: approved.into(),
            snapshot,
        });
    harness.run();
    if matches!(outcome, Approval::Moved) {
        assert!(harness.get_by_label(alternate).is_focused());
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    } else {
        verify_next_decision(&mut harness, catalogue, row)?;
    }
    let confirmed = comparison(&harness, &price).ok_or("Missing confirmed price comparison")?;
    assert!(confirmed.contains(catalogue.text("review.confirmed")));
    assert!(!confirmed.contains(catalogue.text("review.required")));
    assert_eq!(comparison(&harness, &other), Some(unrelated));
    Ok(())
}

fn verify_next_decision(
    harness: &mut egui_kittest::Harness<'_, ShellState>,
    catalogue: &Catalogue,
    row: RowId,
) -> Result<(), Box<dyn std::error::Error>> {
    let label = format!("{} 42", catalogue.text("review.confirm_status"));
    assert!(harness.get_by_label(&label).is_focused());
    let Some(ManualCommand::Review(next)) = harness.state_mut().manual_mut().take_command() else {
        return Err("Missing focus on the next decision".into());
    };
    assert_eq!(
        next.action,
        ManualReviewAction::Focus(ReviewField::Status(row))
    );
    let saved = harness
        .state()
        .manual()
        .review()
        .ok_or("Missing saved approval")?;
    assert_eq!(next.expected, saved.report().version());
    let reviewed = support::execute(saved, &next)?;
    harness
        .state_mut()
        .receive(BackgroundEvent::ReportReviewed {
            expected: next.expected,
            review: reviewed.into(),
            snapshot: next.snapshot,
        });
    harness.run();
    assert!(harness.get_by_label(&label).is_focused());
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    Ok(())
}

#[test]
fn fixed_context_supports_keyboard_editing_without_files_or_submission_controls()
-> Result<(), Box<dyn std::error::Error>> {
    for catalogue in [Catalogue::english()?, Catalogue::german()?] {
        let (review, snapshot) = support::review()?;
        let mut shell = ShellState::default();
        shell.receive(BackgroundEvent::ReportsLoaded {
            reports: vec![review.report().clone()],
            selected: Some(review.report().id()),
        });
        shell.receive(BackgroundEvent::ReferenceUpdated {
            live: snapshot,
            ptu: support::empty_snapshot(UexEnvironment::Ptu)?,
            observed_at: Timestamp::from_seconds(1000),
        });
        let language = catalogue.clone();
        let mut fonts = Some(support::fonts()?);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1000., 1300.))
            .build_ui_state(
                move |ui, shell| {
                    if let Some(files) = fonts.take() {
                        tallyline_ui::api::configure_fonts(ui.ctx(), files);
                    }
                    tallyline_ui::api::show_manual_values(ui, shell, &language);
                },
                shell,
            );
        harness.run();
        for hidden in [
            "manual.context",
            "manual.new",
            "attachment.title",
            "release.title",
        ] {
            assert!(harness.query_by_label(catalogue.text(hidden)).is_none());
        }
        let Some(ManualCommand::Review(command)) = harness.state_mut().manual_mut().take_command()
        else {
            return Err("Missing initial review".into());
        };
        let report = review.report();
        harness
            .state_mut()
            .receive(BackgroundEvent::ReportReviewed {
                expected: command.expected,
                review: review.clone().into(),
                snapshot: command.snapshot,
            });
        harness.run();
        let price = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
        let field = harness.get_by_role_and_label(egui::Role::TextInput, &price);
        assert!(
            field
                .accesskit_node()
                .data()
                .description()
                .is_some_and(|text| text.contains(catalogue.text("review.major")))
        );
        field.focus();
        harness.run();
        harness
            .get_by_role_and_label(egui::Role::TextInput, &price)
            .set_text_value_accesskit("228");
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        let Some(ManualCommand::Edit {
            id,
            expected,
            edits,
            ..
        }) = harness.state_mut().manual_mut().take_command()
        else {
            return Err("Missing explicit edit".into());
        };
        assert_eq!((id, expected), (report.id(), report.version()));
        assert_eq!(
            edits,
            [tallyline_reporting::api::ManualEdit::Price(
                report.rows()[0].id(),
                Some("228".parse()?)
            )]
        );
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    }
    Ok(())
}
