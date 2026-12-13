// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawn permanent-refusal copy intent and committed history presentation.

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tallyline_egui::{Density, Motion, Theme};
use tallyline_shared_kernel::api::model::{ReportId, SubmissionMode, Timestamp};
use tallyline_submission::api::model::{
    JobId, PayloadHash, SubmissionCorrection, SubmissionRejection, SubmissionResolutionAction,
    SubmissionResult, UexErrorCode,
};
use tallyline_ui::api::model::{QueueCommand, ResolutionQueueAction, SubmissionQueue};
use tallyline_ui::api::{self, Catalogue};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_11_r_ui_16__rejected_copy_is_drawn_focused_once_and_new_capture_has_no_action() {
    for theme in [Theme::Dark, Theme::Light, Theme::HighContrast] {
        let refused = |id, correction| {
            super::queued(id, SubmissionMode::DryRun)
                .unwrap()
                .begin(Timestamp::from_seconds(110), PayloadHash::new([8; 32]))
                .unwrap()
                .complete(
                    SubmissionResult::Rejected(SubmissionRejection::new(
                        UexErrorCode::new("opaque_refusal".to_owned()).unwrap(),
                        correction,
                    )),
                    Timestamp::from_seconds(120),
                )
                .unwrap()
        };
        let origin = refused(88, SubmissionCorrection::ReviewClient);
        let new_capture = refused(87, SubmissionCorrection::NewCapture);
        let mut state = SubmissionQueue::default();
        state.received(vec![origin.clone(), new_capture]);
        let catalogue = Catalogue::english().unwrap();
        let mut fonts = Some(super::font_files().unwrap());
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1600.0, 1500.0))
            .build_ui_state(
                move |ui, state: &mut (SubmissionQueue, Vec<QueueCommand>)| {
                    if let Some(fonts) = fonts.take() {
                        api::configure_fonts(ui.ctx(), fonts);
                        tallyline_egui::apply_theme(
                            ui.ctx(),
                            theme,
                            Density::Comfortable,
                            Motion::Reduced,
                        );
                        ui.ctx().set_zoom_factor(2.0);
                    }
                    if let Some(command) =
                        api::show_submission_queue(ui, &mut state.0, &catalogue, theme)
                    {
                        state.1.push(command);
                    }
                },
                (state, Vec::new()),
            );
        harness.run();
        assert!(
            harness
                .query_by_label("Duplicate as new Draft 88")
                .is_none()
        );
        assert!(
            !harness
                .state_mut()
                .0
                .request_resolution(origin.id(), ResolutionQueueAction::DuplicateAsDraft)
        );
        harness
            .state_mut()
            .0
            .received_copy_sources([(origin.id(), origin.revision() - 1)].into());
        harness.run();
        assert!(
            harness
                .query_by_label("Duplicate as new Draft 88")
                .is_none()
        );
        harness
            .state_mut()
            .0
            .received_copy_sources([(origin.id(), origin.revision())].into());
        harness.run();
        let button = harness.query_by_label("Duplicate as new Draft 88");
        assert!(
            button.is_some(),
            "a client-review rejection must draw its explicit copy action"
        );
        button.unwrap().focus();
        harness.run();
        let button = harness.get_by_label("Duplicate as new Draft 88");
        assert!(button.is_focused());
        let bounds = button.rect();
        super::scaled::focus(&harness, "Duplicate as new Draft 88", bounds, theme).unwrap();
        for label in [
            "Duplicate as new Draft 87",
            "Mark received 88",
            "Mark not received 88",
            "Check UEX evidence 88",
            "Retry now 88",
        ] {
            assert!(
                harness.query_by_label(label).is_none(),
                "ineligible action {label}"
            );
        }
        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(
            harness.state().1,
            vec![QueueCommand::Resolve {
                id: JobId(88),
                expected_revision: origin.revision(),
                action: ResolutionQueueAction::DuplicateAsDraft
            }]
        );
        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(
            harness.state().1.len(),
            1,
            "busy copying must not emit another command"
        );
        let queue = &mut harness.state_mut().0;
        queue.received_copy_sources(Default::default());
        queue.received_copy_sources([(origin.id(), origin.revision())].into());
        assert!(!queue.request_resolution(origin.id(), ResolutionQueueAction::DuplicateAsDraft));
        assert_eq!(queue.jobs()[0], origin);
        let committed = origin
            .resolve_delivery(SubmissionResolutionAction::Duplicated {
                report: ReportId(900),
                at: Timestamp::from_seconds(130),
            })
            .unwrap();
        harness.state_mut().0.received(vec![committed]);
        harness.run();
        harness.get_by_label("Separate new Draft: 900");
        assert!(
            harness
                .query_by_label("Duplicate as new Draft 88")
                .is_none()
        );
    }
}
