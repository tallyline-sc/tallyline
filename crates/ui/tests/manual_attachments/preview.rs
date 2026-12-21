// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source-scale rendering and privacy decisions for one selected region.

use super::{fonts, region};
use egui_kittest::{Harness, kittest::Queryable};
use tallyline_submission::api::model::AccountState;
use tallyline_ui::api::model::{BackgroundEvent, ManualAttachmentAction, ManualCommand};
use tallyline_ui::api::{self, Catalogue, ShellState};

pub(super) fn prepared(width: u32, height: u32) -> Result<ShellState, String> {
    let pixels = (0..width * height).map(|i| 0xff00_0000 | i).collect();
    let (mut state, report, preview) = region(width, height, pixels)?;
    state.receive(BackgroundEvent::AttachmentPreview {
        saved: None,
        id: report.id(),
        expected: report.version(),
        preview,
    });
    Ok(state)
}

pub(super) fn editor(
    state: ShellState,
    catalogue: &Catalogue,
) -> Result<Harness<'_, ShellState>, String> {
    let mut fonts = Some(fonts::font_files().map_err(|error| format!("{error:?}"))?);
    Ok(Harness::builder()
        .with_size(egui::vec2(1000.0, 1000.0))
        .build_ui_state(
            move |ui, state| {
                if let Some(fonts) = fonts.take() {
                    api::configure_fonts(ui.ctx(), fonts);
                }
                api::show_manual_attachment_editor(
                    ui,
                    state,
                    catalogue,
                    &AccountState::Unconfigured,
                );
            },
            state,
        ))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_5_r_sub_7__a_narrow_strip_keeps_every_source_pixel_across_the_texture_limit() {
    const LIMIT: usize = 4096;
    let catalogue = Catalogue::english().unwrap();
    for (width, height) in [(4097, 2), (2, 4097), (4096, 2)] {
        let mut state = prepared(width, height).unwrap();
        let context = egui::Context::default();
        api::configure_fonts(&context, fonts::font_files().unwrap());
        for side in [LIMIT, LIMIT / 2] {
            let input = egui::RawInput {
                max_texture_side: Some(side),
                ..Default::default()
            };
            let mut output = context.run_ui(input, |ui| {
                api::show_manual_attachment_editor(
                    ui,
                    &mut state,
                    &catalogue,
                    &AccountState::Unconfigured,
                );
            });
            let updates = std::mem::take(&mut output.textures_delta.set);
            output.textures_delta.clear();
            let mut observed = Vec::new();
            for (id, delta) in &updates {
                if *id == egui::TextureId::default() {
                    continue;
                }
                let [delta] = delta.as_slice() else {
                    panic!("Expected one full upload per texture");
                };
                assert!(delta.image.width() <= side && delta.image.height() <= side);
                assert_eq!(delta.options, egui::TextureOptions::NEAREST);
                let egui::ImageData::Color(image) = &delta.image;
                observed.push((*id, image.resolution(), image.pixels()));
            }
            observed.sort_by_key(|&(id, ..)| id);
            let mut tiles = observed.into_iter();
            for y in (0..height as usize).step_by(side) {
                for x in (0..width as usize).step_by(side) {
                    let (_, [w, h], colours) = tiles
                        .next()
                        .expect("Every part of the crop must be available");
                    assert_eq!(
                        [w, h],
                        [side.min(width as usize - x), side.min(height as usize - y)]
                    );
                    for (i, colour) in colours.iter().enumerate() {
                        let offset = (y + i / w) * width as usize + x + i % w;
                        let [_, r, g, b] = u32::try_from(offset).unwrap().to_be_bytes();
                        assert_eq!(*colour, egui::Color32::from_rgb(r, g, b));
                    }
                }
            }
            assert!(tiles.next().is_none());
            assert!(state.manual_mut().take_command().is_none());
        }
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_5_r_sub_7__a_partial_display_cannot_be_confirmed() {
    for catalogue in [Catalogue::english().unwrap(), Catalogue::german().unwrap()] {
        for (width, height) in [(1, 1_000_000), (1_000_000, 1)] {
            let mut harness = editor(prepared(width, height).unwrap(), &catalogue).unwrap();
            harness.run();
            assert!(
                harness
                    .query_by_label(catalogue.text("attachment.confirm_preview"))
                    .is_none()
            );
            harness.get_by_label(catalogue.text("attachment.preview_unavailable"));
            assert!(harness.state_mut().manual_mut().take_command().is_none());
        }
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_5_r_sub_7__one_accessible_image_keeps_the_full_keyboard_approval_binding() {
    for catalogue in [Catalogue::english().unwrap(), Catalogue::german().unwrap()] {
        let state = prepared(4097, 2).unwrap();
        let report = state.manual().selected().unwrap();
        let expected = (report.id(), report.version());
        let binding = state.manual().attachment_preview().unwrap().binding();
        let mut harness = editor(state, &catalogue).unwrap();
        harness.run();
        harness.get_by_role_and_label(egui::Role::Image, catalogue.text("attachment.preview_alt"));
        harness
            .get_by_role_and_label(
                egui::Role::Button,
                catalogue.text("attachment.confirm_preview"),
            )
            .focus();
        harness.run();
        assert!(harness.state_mut().manual_mut().take_command().is_none());
        harness.key_press(egui::Key::Space);
        harness.run();
        let Some(ManualCommand::Attachment(command)) =
            harness.state_mut().manual_mut().take_command()
        else {
            panic!("Expected an explicit attachment decision");
        };
        assert_eq!((command.id, command.expected), expected);
        let ManualAttachmentAction::ConfirmPreview(preview) = command.action else {
            panic!("Expected a preview confirmation");
        };
        assert_eq!(preview.binding(), binding);
        let displayed = harness.state().manual().attachment_preview().unwrap();
        assert!(std::ptr::eq(
            preview.raster().argb(),
            displayed.raster().argb()
        ));
        assert_eq!(preview.raster().argb().last(), Some(&0xff00_2001));
    }
}

fn visible_tiles(harness: &Harness<'_, ShellState>) -> Vec<(egui::Rect, egui::Rect)> {
    harness
        .output()
        .shapes
        .iter()
        .filter(|shape| shape.shape.texture_id() != egui::TextureId::default())
        .map(|shape| (shape.shape.visual_bounding_rect(), shape.clip_rect))
        .collect()
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_5_r_sub_7__both_scrolled_seams_meet_at_the_last_visible_pixel() {
    let catalogue = Catalogue::english().unwrap();
    let mut harness = editor(prepared(2049, 2049).unwrap(), &catalogue).unwrap();
    harness.run();
    let first = visible_tiles(&harness);
    let [(bounds, clip)] = first.as_slice() else {
        panic!("Expected only the first tile to intersect the viewport, got {first:?}");
    };
    assert_eq!(bounds.size(), egui::Vec2::splat(2048.0));
    harness.hover_at(bounds.intersect(*clip).center());
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: -egui::Vec2::splat(4096.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    for _ in 0..60 {
        harness.step();
    }
    let last = visible_tiles(&harness);
    let [(body, _), (right, _), (bottom, _), (corner, viewport)] = last.as_slice() else {
        panic!("Expected four adjoining tiles, got {last:?}");
    };
    assert_eq!(body.right_bottom(), corner.left_top());
    assert_eq!(right.left_bottom(), corner.left_top());
    assert_eq!(bottom.right_top(), corner.left_top());
    assert_eq!(corner.size(), egui::Vec2::splat(1.0));
    assert!(viewport.contains_rect(*corner));
    assert!(harness.state_mut().manual_mut().take_command().is_none());
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_17_q_automated_r_ui_17a_q_tree__invalid_capture_time_is_linked_until_corrected() {
    use egui::accesskit::{Invalid, Live, Role};
    use egui_kittest::kittest::NodeT;
    use tallyline_reporting::api::AttachmentEdit;
    use tallyline_shared_kernel::api::model::Timestamp;

    for catalogue in [Catalogue::english().unwrap(), Catalogue::german().unwrap()] {
        let mut harness = editor(prepared(4, 2).unwrap(), &catalogue).unwrap();
        harness.run();
        let label = catalogue.text("attachment.time_input");
        let confirm = catalogue.text("attachment.confirm_time");
        let message = catalogue.text("attachment.invalid_time");
        for invalid in ["later", "101", "18446744073709551616"] {
            harness
                .get_by_role_and_label(Role::TextInput, label)
                .set_text_value_accesskit(invalid);
            harness.run();
            harness.get_by_label(confirm).click();
            harness.run();
            assert!(harness.state_mut().manual_mut().take_command().is_none());
            let input = harness.get_by_role_and_label(Role::TextInput, label);
            let node = input.accesskit_node().data();
            assert_eq!(node.invalid(), Some(Invalid::True));
            let error_id = node.error_message().expect("Linked capture time error");
            let error = harness.query_by(|n| n.locate().0 == error_id).unwrap();
            assert_eq!(error.accesskit_node().value().as_deref(), Some(message));
            assert_eq!(error.accesskit_node().live(), Live::Polite);
            input.set_text_value_accesskit("80");
            harness.run();
            let input = harness.get_by_role_and_label(Role::TextInput, label);
            let node = input.accesskit_node().data();
            assert!(node.invalid().is_none());
            assert!(node.error_message().is_none());
            assert!(harness.query_by_label(message).is_none());
            assert!(harness.state_mut().manual_mut().take_command().is_none());
        }
        harness.get_by_label(confirm).click();
        harness.run();
        let Some(ManualCommand::Attachment(command)) =
            harness.state_mut().manual_mut().take_command()
        else {
            panic!("Expected explicit time confirmation");
        };
        assert!(matches!(command.action,
            ManualAttachmentAction::Edit(AttachmentEdit::ConfirmTime(time)) if time == Timestamp::from_seconds(80)));
    }
}

#[test]
fn editing_the_source_retires_the_preview_even_if_a_previous_result_arrives_again() {
    for catalogue in [Catalogue::english().unwrap(), Catalogue::german().unwrap()] {
        let state = prepared(4, 2).unwrap();
        let report = state.manual().selected().unwrap().clone();
        let preview = state.manual().attachment_preview().unwrap().clone();
        let mut harness = editor(state, &catalogue).unwrap();
        harness.run();
        let source = catalogue.text("attachment.source");
        for input in ["another.png", ""] {
            harness
                .get_by_role_and_label(egui::Role::TextInput, source)
                .set_text_value_accesskit(input);
            harness.run();
            assert!(harness.state().manual().attachment_preview().is_none());
            harness
                .state_mut()
                .receive(BackgroundEvent::AttachmentPreview {
                    saved: None,
                    id: report.id(),
                    expected: report.version(),
                    preview: preview.clone(),
                });
            harness.run();
            assert!(
                harness
                    .query_by_label(catalogue.text("attachment.confirm_preview"))
                    .is_none()
            );
            assert!(
                harness
                    .query_by_label(catalogue.text("attachment.preview_alt"))
                    .is_none()
            );
            assert_eq!(harness.state().manual().selected(), Some(&report));
            assert!(harness.state_mut().manual_mut().take_command().is_none());
        }
    }
}

#[test]
fn every_rectangle_edit_retires_the_displayed_image_and_its_confirmation() {
    let catalogue = Catalogue::english().unwrap();
    for field in [
        "attachment.x",
        "attachment.y",
        "attachment.width",
        "attachment.height",
    ] {
        let mut harness = editor(prepared(4, 2).unwrap(), &catalogue).unwrap();
        harness.run();
        harness
            .get_by_role_and_label(egui::Role::SpinButton, catalogue.text(field))
            .increment_accesskit();
        harness.run();
        assert!(
            harness.state().manual().attachment_preview().is_none(),
            "{field}"
        );
        assert!(
            harness
                .query_by_label(catalogue.text("attachment.confirm_preview"))
                .is_none()
        );
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    }
}

#[test]
fn draft_switch_drops_private_inputs_and_passive_refresh_preserves_them() {
    use egui_kittest::kittest::NodeT;
    use tallyline_reporting::api::model::{Report, ReportId};

    let catalogue = Catalogue::english().unwrap();
    let state = prepared(4, 2).unwrap();
    let first = state.manual().selected().unwrap().clone();
    let second = Report::manual(
        ReportId(2),
        first.key(),
        first.observed_at(),
        Some("4.10.2"),
    )
    .unwrap();
    let mut harness = editor(state, &catalogue).unwrap();
    harness.run();
    let source = catalogue.text("attachment.source");
    harness
        .get_by_role_and_label(egui::Role::TextInput, source)
        .set_text_value_accesskit("personal.png");
    harness.run();
    for field in ["attachment.width", "attachment.height"] {
        harness
            .get_by_role_and_label(egui::Role::SpinButton, catalogue.text(field))
            .increment_accesskit();
        harness.run();
    }
    for selected in [None, Some(second.id())] {
        harness.state_mut().receive(BackgroundEvent::ReportsLoaded {
            reports: vec![first.clone(), second.clone()],
            selected,
        });
        harness.run();
        let path = harness.get_by_role_and_label(egui::Role::TextInput, source);
        let width = harness
            .get_by_role_and_label(egui::Role::SpinButton, catalogue.text("attachment.width"));
        assert_eq!(
            path.accesskit_node().value().unwrap_or_default(),
            if selected.is_none() {
                "personal.png"
            } else {
                ""
            }
        );
        assert_eq!(
            width.accesskit_node().numeric_value().unwrap_or_default(),
            if selected.is_none() { 5.0 } else { 0.0 }
        );
        assert_eq!(
            harness
                .get_by_label(catalogue.text("attachment.prepare"))
                .accesskit_node()
                .is_disabled(),
            selected.is_some()
        );
    }
}

#[derive(Debug)]
struct Dropped {
    read: std::sync::atomic::AtomicBool,
}

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        std::path::Path::new("dropped.png")
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        self.read.store(true, std::sync::atomic::Ordering::Relaxed);
        Err("Only the path is available".to_owned())
    }
}

#[test]
fn a_drop_only_changes_an_enabled_editor_and_cannot_reuse_confirmation() {
    use egui_kittest::kittest::NodeT;

    let catalogue = Catalogue::english().unwrap();
    let mut harness = editor(prepared(4, 2).unwrap(), &catalogue).unwrap();
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.view"))
        .click();
    harness.run();
    let Some(ManualCommand::Attachment(request)) = harness.state_mut().manual_mut().take_command()
    else {
        panic!("Expected an explicit request")
    };
    let source = catalogue.text("attachment.source");
    let file = std::sync::Arc::new(Dropped {
        read: std::sync::atomic::AtomicBool::new(false),
    });
    harness.input_mut().dropped_files.push(file.clone());
    harness.run();
    assert_eq!(
        harness
            .get_by_role_and_label(egui::Role::TextInput, source)
            .accesskit_node()
            .value()
            .unwrap_or_default(),
        ""
    );
    let preview = harness
        .state()
        .manual()
        .attachment_preview()
        .unwrap()
        .clone();
    harness
        .state_mut()
        .receive(BackgroundEvent::AttachmentPreview {
            saved: None,
            id: request.id,
            expected: request.expected,
            preview,
        });
    harness.run();
    harness.input_mut().dropped_files.push(file.clone());
    harness.run();
    assert_eq!(
        harness
            .get_by_role_and_label(egui::Role::TextInput, source)
            .accesskit_node()
            .value()
            .unwrap_or_default(),
        "dropped.png"
    );
    assert!(!file.read.load(std::sync::atomic::Ordering::Relaxed));
    assert!(harness.state().manual().attachment_preview().is_none());
    assert!(harness.state_mut().manual_mut().take_command().is_none());
}

#[test]
fn the_pan_actions_reach_the_last_pixel_and_return_to_the_first() {
    use egui_kittest::kittest::NodeT;

    let catalogue = Catalogue::english().unwrap();
    let mut harness = editor(prepared(2049, 521).unwrap(), &catalogue).unwrap();
    harness.run();
    for action in [
        "attachment.pan_right",
        "attachment.pan_down",
        "attachment.pan_left",
        "attachment.pan_up",
    ] {
        let label = catalogue.text(action);
        for _ in 0..5 {
            let button = harness.get_by_label(label);
            if button.accesskit_node().is_disabled() {
                break;
            }
            button.click_accesskit();
            harness.run();
        }
        assert!(
            harness.get_by_label(label).accesskit_node().is_disabled(),
            "{action}"
        );
        if action == "attachment.pan_down" {
            let last = visible_tiles(&harness);
            let (tile, clip) = last.last().unwrap();
            assert!(clip.contains(tile.right_bottom()));
        }
    }
    let first = visible_tiles(&harness);
    assert!(first[0].1.contains(first[0].0.left_top()));
    assert!(harness.state_mut().manual_mut().take_command().is_none());
}

#[test]
fn a_smaller_renderer_limit_keeps_the_edited_preview_cancellable() {
    let catalogue = Catalogue::english().unwrap();
    let mut harness = editor(prepared(2050, 3).unwrap(), &catalogue).unwrap();
    harness.run();
    harness
        .get_by_label(catalogue.text("attachment.trim"))
        .click();
    harness.run();
    harness.input_mut().max_texture_side = Some(1024);
    harness.step();
    assert!(
        harness
            .query_by_label(catalogue.text("attachment.confirm_preview"))
            .is_none()
    );
    harness
        .get_by_label(catalogue.text("attachment.cancel_crop"))
        .click_accesskit();
    harness.run();
    harness.get_by_label(catalogue.text("attachment.trim"));
    assert!(harness.state_mut().manual_mut().take_command().is_none());
}
