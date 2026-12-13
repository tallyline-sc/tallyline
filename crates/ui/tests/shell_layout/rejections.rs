// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive rejection notices and their local dismissal.

use crate::Fixture;
use egui::Key;
use egui::accesskit::{Live, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{AccessKitNode, NodeT, Queryable};
use tallyline_shared_kernel::api::model::{ReportId, Timestamp};
use tallyline_submission::api::model::{
    SubmissionCorrection, SubmissionJob, SubmissionResolutionAction, SubmissionResult,
};
use tallyline_ui::api::model::{BackgroundEvent, View};
use tallyline_workflows::api::model::{AppSettings, UiLanguage};

#[path = "../resources/translation.rs"]
mod translation;

fn publish(harness: &mut Harness<'_, Fixture>, jobs: Vec<SubmissionJob>) {
    let update = Box::new(super::update(jobs));
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SubmissionUpdated(update));
    harness.run();
}

fn polite<'tree>(harness: &'tree Harness<'_, Fixture>, label: &'tree str) -> AccessKitNode<'tree> {
    let node = harness
        .get_by_role_and_label(Role::Label, label)
        .accesskit_node();
    assert_eq!(node.live(), Live::Polite, "{label}");
    node
}

fn german(key: &str, job: &str) -> Result<String, String> {
    translation::german(
        include_str!("../../languages/de-DE/queue.ftl"),
        key,
        &[("job", job)],
    )
    .ok_or_else(|| format!("missing German queue message {key}"))
}

fn dismiss_by_keyboard(harness: &mut Harness<'_, Fixture>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).focus();
    harness.run();
    let button = harness.get_by_label(label);
    assert!(button.is_focused());
    assert!(harness.ctx.content_rect().contains_rect(button.rect()));
    harness.key_press(Key::Space);
    harness.run();
    assert!(harness.query_by_label(label).is_none());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_17_q_automated_r_ui_17a_q_tree__rejection_notices_are_passive_and_dismissed_individually()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(1000.0, 800.0))?;
    let review = "UEX rejected submission 41. Check the error code in the queue.";
    let capture =
        "UEX rejected submission 42. Make a new observation with a supported game version.";
    let unknown = "The outcome of submission 43 is unknown. Check the receipt in the queue.";
    let history = "UEX rejected submission 44. Check the error code in the queue.";
    let historic = super::rejected(44, SubmissionCorrection::ReviewClient)?;
    publish(
        &mut harness,
        vec![
            super::sending(41)?,
            super::sending(42)?,
            super::sending(44)?,
            historic,
        ],
    );
    assert!(harness.query_by_label(history).is_none());
    harness.get_by_label("Search terminals").focus();
    harness.run();

    let first = super::rejected(41, SubmissionCorrection::ReviewClient)?;
    publish(&mut harness, vec![first.clone()]);
    let initial = polite(&harness, review).id();
    assert!(harness.get_by_label("Search terminals").is_focused());
    assert_eq!(harness.state().shell.view(), View::Reference);

    harness.state_mut().shell.show_submission_queue();
    harness.run();
    let second = super::rejected(42, SubmissionCorrection::NewCapture)?;
    let unresolved = super::completed(43, SubmissionResult::Unknown)?;
    publish(
        &mut harness,
        vec![
            first.clone(),
            super::sending(41)?,
            second.clone(),
            unresolved,
        ],
    );
    assert_eq!(polite(&harness, review).id(), initial);
    assert_ne!(polite(&harness, capture).id(), initial);
    let uncertain = polite(&harness, unknown).id();
    dismiss_by_keyboard(&mut harness, "Dismiss rejection notice for submission 42");
    assert!(harness.query_by_label(capture).is_none());
    assert_eq!(polite(&harness, review).id(), initial);

    let copied = first
        .resolve_delivery(SubmissionResolutionAction::Duplicated {
            report: ReportId(900),
            at: Timestamp::from_seconds(130),
        })
        .unwrap();
    publish(
        &mut harness,
        vec![copied, first, second, super::sending(42)?],
    );
    for message in [review, capture, history] {
        assert!(harness.query_by_label(message).is_none());
    }
    assert_eq!(polite(&harness, unknown).id(), uncertain);
    let shell = &mut harness.state_mut().shell;
    assert_eq!(shell.submission_jobs().len(), 4);
    assert_eq!(shell.view(), View::Queue);
    assert!(shell.take_submission_command().is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn german_rejection_notices_support_assistive_dismissal_after_an_empty_snapshot()
-> Result<(), String> {
    let mut harness = crate::shell(egui::vec2(1000.0, 800.0))?;
    let settings = AppSettings::default().with_ui_language(UiLanguage::German);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(settings));
    publish(&mut harness, vec![]);
    let first = super::rejected(45, SubmissionCorrection::ReviewClient)?;
    let second = super::rejected(46, SubmissionCorrection::NewCapture)?;
    publish(&mut harness, vec![first, second]);

    let review = german("queue-rejected_review_notice", "45")?;
    let capture = german("queue-rejected_capture_notice", "46")?;
    let dismiss = german("queue-dismiss_rejection", "45")?;
    let initial = polite(&harness, &capture).id();
    assert_ne!(polite(&harness, &review).id(), initial);
    harness
        .get_by_role_and_label(Role::Button, &dismiss)
        .click_accesskit();
    harness.run();
    assert!(harness.query_by_label(&review).is_none());
    assert_eq!(polite(&harness, &capture).id(), initial);
    let shell = &mut harness.state_mut().shell;
    assert!(shell.take_submission_command().is_none());
    Ok(())
}
