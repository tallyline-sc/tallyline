// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Navigation paint follows semantic selection and the approved Tabler outlines.

use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_egui::symbols;
use tallyline_workflows::api::model::Theme;

#[test]
fn navigation_buttons_and_their_paint_fit_the_sidebar_and_rail_at_both_scales() {
    for (width, panel_width) in [(1100.0, 232.0), (800.0, 48.0)] {
        for zoom in [1.0, 2.0] {
            let mut harness =
                super::configured_shell(egui::vec2(width, 640.0) * zoom, Theme::Light, zoom)
                    .unwrap();
            harness.run();
            let home = harness
                .get_by_role_and_label(egui::Role::Button, "Home")
                .rect();
            let panel = harness
                .output()
                .shapes
                .iter()
                .find_map(|shape| {
                    let egui::Shape::Rect(frame) = &shape.shape else {
                        return None;
                    };
                    (frame.rect.contains(home.center()) && frame.rect.height() > frame.rect.width())
                        .then_some(frame.rect.intersect(shape.clip_rect))
                })
                .unwrap();
            assert!(
                panel.width() <= panel_width,
                "button area {panel:?} exceeds {panel_width}"
            );
            for (label, symbol) in [
                ("Home", symbols::HOME),
                ("Reference data", symbols::LIST_DETAILS),
                ("Manual Report", symbols::FORMS),
                ("Queue and history", symbols::HISTORY_TOGGLE),
                ("Settings", symbols::SETTINGS),
                ("Back to setup", symbols::ARROW_LEFT),
                ("Help", symbols::HELP_CIRCLE),
            ] {
                let control = harness
                    .get_by_role_and_label(egui::Role::Button, label)
                    .rect();
                let (cell, _) =
                    crate::symbol_paint::find(harness.output(), symbol).expect("navigation icon");
                assert!(
                    control.expand(0.01).contains_rect(cell),
                    "{label} at {zoom}x"
                );
                assert!(
                    panel.contains_rect(control)
                        && crate::input_frame_paint::visible(&harness, control),
                    "{label} at {zoom}x: button {control:?} must fit panel {panel:?} and clip"
                );
            }
            harness
                .get_by_role_and_label(egui::Role::Button, "Queue and history")
                .click();
            harness.run();
            harness.get_by_label("Submission queue and history");
        }
    }
}

#[test]
fn navigation_paints_tabler_icons_and_the_selected_accent_surface_in_each_theme() {
    for (theme, ui_theme) in [
        (Theme::Dark, tallyline_egui::Theme::Dark),
        (Theme::Light, tallyline_egui::Theme::Light),
        (Theme::HighContrast, tallyline_egui::Theme::HighContrast),
    ] {
        for width in [800.0, 1100.0] {
            let mut harness =
                super::configured_shell(egui::vec2(width, 640.0), theme, 1.0).unwrap();
            harness.run();
            let selected = harness
                .get_by_role_and_label(egui::Role::Button, "Reference data")
                .rect();
            let expected = ui_theme.palette().color("accent-subtle-bg").unwrap();
            assert!(harness.output().shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == expected && rect.rect.contains_rect(selected))), "{theme:?} {width}: selected navigation uses accent-subtle-bg");
            let (_, enabled) = crate::symbol_paint::find(harness.output(), symbols::SETTINGS)
                .expect("enabled settings");
            let (_, disabled) =
                crate::symbol_paint::find(harness.output(), symbols::HOME).expect("disabled home");
            assert_eq!(enabled, ui_theme.palette().color("text-primary").unwrap());
            assert!(disabled.a() > 0 && disabled.a() < enabled.a());
            assert!(
                harness
                    .get_by_role_and_label(egui::Role::Button, "Home")
                    .accesskit_node()
                    .is_disabled()
            );
            harness
                .get_by_role_and_label(egui::Role::Button, "Settings")
                .click();
            harness.run();
            assert_eq!(
                harness.state().shell.view(),
                tallyline_ui::api::model::View::Settings
            );
            harness.get_by_label("Back to setup").click();
            harness.run();
            assert_eq!(
                harness.state().shell.view(),
                tallyline_ui::api::model::View::Onboarding
            );
        }
    }
}
