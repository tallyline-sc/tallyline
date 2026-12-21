// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard, pointer and privacy contracts for a narrower private preview.

use super::preview::{editor, prepared};
use egui::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{ManualAttachmentAction, ManualCommand};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_5_r_sub_7_q_manual__a_smaller_region_needs_its_own_full_size_review() {
    for catalogue in [Catalogue::english().unwrap(), Catalogue::german().unwrap()] {
        let state = prepared(12, 8).unwrap();
        let original = state.manual().attachment_preview().unwrap().clone();
        let report = state.manual().selected().unwrap().clone();
        let mut harness = editor(state, &catalogue).unwrap();
        harness.run();
        harness
            .get_by_label(catalogue.text("attachment.trim"))
            .focus();
        harness.run();
        harness.key_press(egui::Key::Space);
        harness.run();
        assert!(
            harness
                .get_by_role_and_label(Role::SpinButton, catalogue.text("attachment.trim_left"))
                .is_focused()
        );
        let review = catalogue.text("attachment.review_crop");
        let confirm = catalogue.text("attachment.confirm_preview");
        assert!(harness.query_by_label(confirm).is_none());
        assert!(harness.get_by_label(review).accesskit_node().is_disabled());
        for (field, pixels) in [
            ("attachment.trim_left", 2.0),
            ("attachment.trim_top", 1.0),
            ("attachment.trim_right", 3.0),
            ("attachment.trim_bottom", 2.0),
        ] {
            harness
                .get_by_role_and_label(Role::SpinButton, catalogue.text(field))
                .set_value_accesskit(pixels);
            harness.run();
        }
        harness.get_by_label(review).click();
        harness.run();
        let image =
            harness.get_by_role_and_label(Role::Image, catalogue.text("attachment.preview_alt"));
        assert_eq!(image.rect().size(), egui::vec2(7.0, 5.0));
        assert_eq!(harness.state().manual().selected(), Some(&report));
        assert!(harness.state_mut().manual_mut().take_command().is_none());
        harness.get_by_label(confirm).focus();
        harness.run();
        harness.key_press(egui::Key::Space);
        harness.run();
        let Some(ManualCommand::Attachment(request)) =
            harness.state_mut().manual_mut().take_command()
        else {
            panic!("Expected a crop confirmation")
        };
        let ManualAttachmentAction::ConfirmCrop { preview, region } = request.action else {
            panic!("Expected the displayed subregion")
        };
        assert_eq!(
            (request.id, request.expected),
            (report.id(), report.version())
        );
        assert!(std::ptr::eq(original.raster(), preview.raster()));
        assert_eq!(region.rectangle(), [2, 1, 7, 5]);
    }
}

#[test]
fn crop_and_replacement_withhold_both_release_actions_until_cancelled() {
    use tallyline_shared_kernel::api::model::Timestamp;
    use tallyline_submission::api::model::{AccountState, Persistence, ScreenshotPolicy};
    use tallyline_ui::api::model::BackgroundEvent;
    use tallyline_ui::api::{self, ShellState};
    use tallyline_workflows::api::model::{AppSettings, Theme};

    let mut state = prepared(8, 6).unwrap();
    let report = state.manual().selected().unwrap().clone();
    let account = AccountState::Validated {
        username: "test".to_owned(),
        validated_at: Timestamp::from_seconds(1000),
        persistence: Persistence::Session,
    };
    state.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::System, true),
    ));
    state.receive(BackgroundEvent::CredentialsUpdated {
        account: account.clone(),
        failure: None,
        available_token: true,
        fallback_available: false,
    });
    state.receive(BackgroundEvent::AttachmentStatus {
        id: report.id(),
        expected: report.version(),
        account: account.clone(),
        policy: Ok(ScreenshotPolicy::Unknown),
        readiness: Ok(()),
    });
    let catalogue = Catalogue::english().unwrap();
    let mut fonts = Some(super::fonts::font_files().unwrap());
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(900.0, 1500.0))
        .build_ui_state(
            |ui, state: &mut ShellState| {
                if let Some(fonts) = fonts.take() {
                    api::configure_fonts(ui.ctx(), fonts);
                }
                api::show_manual_attachment_editor(ui, state, &catalogue, &account);
                api::show_submission_controls(ui, state, &catalogue);
            },
            state,
        );
    harness.run();
    for (action, blocked) in [
        ("attachment.open_panels", true),
        ("attachment.close_panels", false),
        ("attachment.trim", true),
        ("attachment.cancel_crop", false),
        ("attachment.source", true),
        ("attachment.discard_source", false),
    ] {
        if action == "attachment.source" {
            harness
                .get_by_role_and_label(Role::TextInput, catalogue.text(action))
                .set_text_value_accesskit("next.png");
        } else {
            harness.get_by_label(catalogue.text(action)).click();
        }
        harness.run();
        if action == "attachment.open_panels" {
            harness.get_by_label(catalogue.text("attachment.inspect_block"));
            assert!(
                harness
                    .query_by_label(catalogue.text("attachment.confirm_preview"))
                    .is_none()
            );
        }
        for button in ["release.manual", "release.test"] {
            let node = harness.get_by_label(catalogue.text(button));
            assert_eq!(
                node.accesskit_node().is_disabled(),
                blocked,
                "{action} {button}"
            );
        }
        assert_eq!(harness.state().manual().selected(), Some(&report));
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    }
}

#[test]
fn overlapping_insets_cannot_be_reviewed_and_cancellation_restores_the_parent() {
    let catalogue = Catalogue::english().unwrap();
    let mut harness = editor(prepared(5, 6).unwrap(), &catalogue).unwrap();
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.trim"))
        .click();
    harness.run();
    for edge in ["attachment.trim_left", "attachment.trim_right"] {
        harness
            .get_by_role_and_label(Role::SpinButton, catalogue.text(edge))
            .set_value_accesskit(3.0);
        harness.run();
    }
    harness.get_by_label(catalogue.text("attachment.invalid_crop"));
    assert!(
        harness
            .get_by_label(catalogue.text("attachment.review_crop"))
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        harness
            .query_by_label(catalogue.text("attachment.confirm_preview"))
            .is_none()
    );
    harness
        .get_by_label(catalogue.text("attachment.cancel_crop"))
        .click();
    harness.run();
    let image =
        harness.get_by_role_and_label(Role::Image, catalogue.text("attachment.preview_alt"));
    assert_eq!(image.rect().size(), egui::vec2(5.0, 6.0));
    assert!(harness.state_mut().manual_mut().take_command().is_none());
}

#[test]
fn a_crop_crossing_four_tiles_retains_exact_texture_coordinates_at_both_scales() {
    let catalogue = Catalogue::english().unwrap();
    let mut harness = editor(prepared(2050, 2050).unwrap(), &catalogue).unwrap();
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.trim"))
        .click();
    harness.run();
    for edge in ["attachment.trim_left", "attachment.trim_top"] {
        harness
            .get_by_role_and_label(Role::SpinButton, catalogue.text(edge))
            .set_value_accesskit(2047.0);
        harness.run();
    }
    harness
        .get_by_label(catalogue.text("attachment.review_crop"))
        .click();
    harness.run();
    for scale in [1.0, 2.0] {
        let image = harness
            .get_by_role_and_label(Role::Image, catalogue.text("attachment.preview_alt"))
            .rect();
        assert_eq!(image.size(), egui::Vec2::splat(3.0 * scale));
        let tiles: Vec<_> = harness
            .output()
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Mesh(mesh) = &shape.shape
                    && mesh.texture_id != egui::TextureId::default()
                {
                    Some((mesh.calc_bounds(), mesh.vertices[0].uv, mesh.vertices[3].uv))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(tiles.len(), 4);
        let edge = 2047.0 / 2048.0;
        for (index, (rect, first, last)) in tiles.iter().enumerate() {
            let x = index % 2;
            let y = index / 2;
            let start = [0.0, scale];
            let size = [scale, 2.0 * scale];
            assert_eq!(rect.min, image.min + egui::vec2(start[x], start[y]));
            assert_eq!(rect.size(), egui::vec2(size[x], size[y]));
            assert_eq!(*first, egui::pos2([edge, 0.0][x], [edge, 0.0][y]));
            assert_eq!(*last, egui::pos2(1.0, 1.0));
        }
        if scale < 2.0 {
            harness
                .get_by_label(catalogue.text("attachment.zoom_in"))
                .click();
            harness.run();
        }
    }
}
