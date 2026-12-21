// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Attachment results arriving after edits, failed delivery or a change of Draft.

use super::preview::{editor, prepared};
use egui::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_reporting::api::RepositoryError;
use tallyline_reporting::api::model::{Report, ReportId};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_submission::api::model::{AccountState, Persistence, ScreenshotPolicy};
use tallyline_ui::api::model::{BackgroundEvent, ManualAttachmentAction, ManualCommand};
use tallyline_ui::api::{self, Catalogue, ShellState};
use tallyline_workflows::api::{ManualAttachmentFailure, WorkingCopyFailure};

#[test]
fn a_delayed_view_finishes_only_the_request_on_its_own_draft() {
    let catalogue = Catalogue::english().unwrap();
    let (state, first, preview) = super::selected().unwrap();
    let second = Report::manual(
        ReportId(2),
        first.key(),
        first.observed_at(),
        Some("4.10.2"),
    )
    .unwrap();
    let mut harness = editor(state, &catalogue).unwrap();
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.view"))
        .click();
    harness.run();
    assert!(matches!(
        harness.state_mut().manual_mut().take_command(),
        Some(ManualCommand::Attachment(_))
    ));
    harness.state_mut().receive(BackgroundEvent::ReportsLoaded {
        reports: vec![second.clone()],
        selected: Some(second.id()),
    });
    harness
        .state_mut()
        .receive(BackgroundEvent::AttachmentPreview {
            saved: None,
            id: first.id(),
            expected: first.version(),
            preview,
        });
    assert_eq!(harness.state().manual().selected(), Some(&second));
    harness.state_mut().receive(BackgroundEvent::ReportsLoaded {
        reports: vec![first.clone()],
        selected: Some(first.id()),
    });
    harness.run();
    assert!(harness.state().manual().attachment_preview().is_none());
    assert!(
        !harness
            .get_by_label(catalogue.text("attachment.view"))
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_failed_file_or_restore_request_keeps_the_replacement_pending() {
    let catalogue = Catalogue::english().unwrap();
    for key in ["attachment.prepare", "attachment.view"] {
        let mut harness = editor(prepared(4, 2).unwrap(), &catalogue).unwrap();
        harness.run();
        harness
            .get_by_role_and_label(Role::TextInput, catalogue.text("attachment.source"))
            .set_text_value_accesskit("personal.png");
        harness.run();
        harness.get_by_label(catalogue.text(key)).click();
        harness.run();
        let command = harness.state_mut().manual_mut().take_command().unwrap();
        if key == "attachment.prepare" {
            harness.state_mut().manual_mut().failed_delivery(command);
        } else {
            let ManualCommand::Attachment(request) = command else {
                panic!("Expected a restore request")
            };
            harness
                .state_mut()
                .receive(BackgroundEvent::AttachmentFailed {
                    id: request.id,
                    expected: request.expected,
                    failure: ManualAttachmentFailure::WorkingCopy(
                        WorkingCopyFailure::MissingOrChanged,
                    ),
                });
        }
        harness.run();
        harness.get_by_label(catalogue.text("attachment.discard_source"));
        assert_eq!(
            harness
                .get_by_role_and_label(Role::TextInput, catalogue.text("attachment.source"))
                .accesskit_node()
                .value()
                .as_deref(),
            Some("personal.png")
        );
        assert!(harness.state().manual().attachment_preview().is_none());
    }
}

#[test]
fn a_failed_policy_request_requires_an_explicit_retry() {
    let (state, report, _) = super::selected().unwrap();
    let account = AccountState::Validated {
        username: "test".to_owned(),
        validated_at: Timestamp::from_seconds(1000),
        persistence: Persistence::Session,
    };
    let catalogue = Catalogue::english().unwrap();
    let mut fonts = Some(super::fonts::font_files().unwrap());
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(900.0, 1000.0))
        .build_ui_state(
            |ui, state: &mut ShellState| {
                if let Some(fonts) = fonts.take() {
                    api::configure_fonts(ui.ctx(), fonts);
                }
                api::show_manual_attachment_editor(ui, state, &catalogue, &account);
            },
            state,
        );
    harness.run();
    assert!(harness.state_mut().manual_mut().take_command().is_some());
    harness
        .state_mut()
        .receive(BackgroundEvent::AttachmentFailed {
            id: report.id(),
            expected: report.version(),
            failure: ManualAttachmentFailure::Report(RepositoryError::Conflict),
        });
    harness.run();
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    harness
        .get_by_label(catalogue.text("attachment.check"))
        .click();
    harness.run();
    assert!(harness.state_mut().manual_mut().take_command().is_some());
}

#[test]
fn a_missing_copy_clears_a_previous_passed_check() {
    let (mut state, report, _) = super::selected().unwrap();
    state.receive(BackgroundEvent::AttachmentStatus {
        id: report.id(),
        expected: report.version(),
        account: AccountState::Unconfigured,
        policy: Ok(ScreenshotPolicy::Unknown),
        readiness: Ok(()),
    });
    let catalogue = Catalogue::english().unwrap();
    let mut harness = editor(state, &catalogue).unwrap();
    harness.run();
    harness.get_by_label(catalogue.text("attachment.ready"));
    harness
        .get_by_label(catalogue.text("attachment.view"))
        .click();
    harness.run();
    harness
        .state_mut()
        .receive(BackgroundEvent::AttachmentFailed {
            id: report.id(),
            expected: report.version(),
            failure: ManualAttachmentFailure::WorkingCopy(WorkingCopyFailure::MissingOrChanged),
        });
    harness.run();
    harness.get_by_label(catalogue.text("attachment.missing_or_changed"));
    assert!(
        harness
            .query_by_label(catalogue.text("attachment.ready"))
            .is_none()
    );
}

#[test]
fn a_committed_crop_forgets_the_larger_file_selection() {
    use tallyline_reporting::api::AttachmentEdit;
    use tallyline_reporting::api::model::AttachmentRegion;
    let catalogue = Catalogue::english().unwrap();
    let mut harness = editor(prepared(8, 6).unwrap(), &catalogue).unwrap();
    harness.run();
    let source = catalogue.text("attachment.source");
    harness
        .get_by_role_and_label(Role::TextInput, source)
        .set_text_value_accesskit("personal.png");
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.prepare"))
        .click();
    harness.run();
    let Some(ManualCommand::Attachment(request)) = harness.state_mut().manual_mut().take_command()
    else {
        panic!("Expected a selection")
    };
    assert!(!format!("{request:?}").contains("personal.png"));
    let preview = prepared(8, 6)
        .unwrap()
        .manual()
        .attachment_preview()
        .unwrap()
        .clone();
    let binding = preview
        .binding()
        .cropped(AttachmentRegion::new(1, 1, 6, 4).unwrap())
        .unwrap();
    let mut report = harness.state().manual().selected().unwrap().clone();
    report
        .edit_attachment(AttachmentEdit::Select(binding, preview.time()))
        .unwrap();
    harness
        .state_mut()
        .receive(BackgroundEvent::AttachmentPreview {
            id: request.id,
            expected: request.expected,
            saved: None,
            preview,
        });
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.trim"))
        .click();
    harness.run();
    harness.state_mut().receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report],
        selected: None,
    });
    harness.run();
    assert_eq!(
        harness
            .get_by_role_and_label(Role::TextInput, source)
            .accesskit_node()
            .value()
            .unwrap_or_default(),
        ""
    );
    assert_eq!(
        harness
            .get_by_role_and_label(Role::SpinButton, catalogue.text("attachment.width"))
            .accesskit_node()
            .numeric_value()
            .unwrap_or_default(),
        0.0
    );
    assert!(
        harness
            .get_by_label(catalogue.text("attachment.prepare"))
            .accesskit_node()
            .is_disabled()
    );
    assert!(harness.state().manual().attachment_preview().is_none());
}

#[test]
fn a_failed_crop_with_missing_parent_offers_the_full_preview_for_repair() {
    let catalogue = Catalogue::english().unwrap();
    let mut harness = editor(prepared(6, 4).unwrap(), &catalogue).unwrap();
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.trim"))
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::SpinButton, catalogue.text("attachment.trim_top"))
        .increment_accesskit();
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.review_crop"))
        .click();
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.confirm_preview"))
        .click();
    harness.run();
    let Some(ManualCommand::Attachment(request)) = harness.state_mut().manual_mut().take_command()
    else {
        panic!("Expected a crop")
    };
    harness
        .state_mut()
        .receive(BackgroundEvent::AttachmentFailed {
            id: request.id,
            expected: request.expected,
            failure: ManualAttachmentFailure::WorkingCopy(WorkingCopyFailure::MissingOrChanged),
        });
    harness.run();
    harness.get_by_label(catalogue.text("attachment.missing_or_changed"));
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Image, catalogue.text("attachment.preview_alt"))
            .rect()
            .size(),
        egui::vec2(6.0, 4.0)
    );
    assert!(
        harness
            .query_by_label(catalogue.text("attachment.trim"))
            .is_none()
    );
    assert!(
        harness
            .query_by_label(catalogue.text("attachment.confirm_preview"))
            .is_none()
    );
    harness.get_by_label(catalogue.text("attachment.repair"));
    assert!(harness.state_mut().manual_mut().take_command().is_none());
}

#[test]
fn preparing_the_same_path_again_shows_only_the_new_contents() {
    use tallyline_reporting::api::AttachmentEdit;
    use tallyline_reporting::api::model::{AttachmentBinding, ImageHash};
    use tallyline_shared_kernel::api::model::ImageRaster;
    use tallyline_workflows::api::ManualAttachmentPreview;

    let catalogue = Catalogue::english().unwrap();
    let (state, mut report, previous) = super::selected().unwrap();
    let mut harness = editor(state, &catalogue).unwrap();
    harness.run();
    let source = catalogue.text("attachment.source");
    harness
        .get_by_role_and_label(Role::TextInput, source)
        .set_text_value_accesskit("same.png");
    harness.run();
    for field in ["attachment.width", "attachment.height"] {
        harness
            .get_by_role_and_label(Role::SpinButton, catalogue.text(field))
            .set_value_accesskit(2.0);
        harness.run();
    }
    for value in [2, 3] {
        harness
            .get_by_label(catalogue.text("attachment.prepare"))
            .click();
        harness.run();
        let Some(ManualCommand::Attachment(request)) =
            harness.state_mut().manual_mut().take_command()
        else {
            panic!("Expected a request for the same file")
        };
        let ManualAttachmentAction::Prepare { region, .. } = request.action else {
            panic!("Expected an explicit file request")
        };
        assert!(harness.state().manual().attachment_preview().is_none());
        let binding = AttachmentBinding::new(ImageHash::new([value; 32]), region);
        let pixels = ImageRaster::new(2, 2, vec![0xff00_0000 | u32::from(value); 4]).unwrap();
        let preview = ManualAttachmentPreview::new(binding, previous.time(), pixels).unwrap();
        report
            .edit_attachment(AttachmentEdit::Select(binding, previous.time()))
            .unwrap();
        harness
            .state_mut()
            .receive(BackgroundEvent::AttachmentPreview {
                id: request.id,
                expected: request.expected,
                saved: Some(Box::new(report.clone())),
                preview,
            });
        harness.run();
        assert_eq!(harness.state().manual().selected(), Some(&report));
        let displayed = harness.state().manual().attachment_preview().unwrap();
        assert_eq!(displayed.binding(), binding);
        assert_eq!(
            displayed.raster().argb(),
            &[0xff00_0000 | u32::from(value); 4]
        );
        assert_eq!(
            harness
                .get_by_role_and_label(Role::TextInput, source)
                .accesskit_node()
                .value()
                .as_deref(),
            Some("same.png")
        );
        assert!(!report.attachment().unwrap().preview_confirmed());
    }
}
