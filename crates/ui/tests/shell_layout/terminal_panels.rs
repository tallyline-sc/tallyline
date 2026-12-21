// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard inspection at the minimum desktop size with separate large panel views.

use egui::{Key, Rect, Role};
use egui_kittest::{Harness, kittest::Queryable};
use tallyline_shared_kernel::api::model::ImageRaster;
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, ManualCommand};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

pub(super) const FIELDS: [(&str, &str); 18] = [
    ("panel_file", "terminal.png"),
    ("header_bottom", "8"),
    ("location_tl_x", "2"),
    ("location_tl_y", "10"),
    ("location_tr_x", "150"),
    ("location_tr_y", "10"),
    ("location_br_x", "150"),
    ("location_br_y", "60"),
    ("location_bl_x", "2"),
    ("location_bl_y", "60"),
    ("shop_tl_x", "160"),
    ("shop_tl_y", "10"),
    ("shop_tr_x", "710"),
    ("shop_tr_y", "10"),
    ("shop_br_x", "710"),
    ("shop_br_y", "310"),
    ("shop_bl_x", "160"),
    ("shop_bl_y", "310"),
];

fn enter_outline(harness: &mut Harness<'_, crate::Fixture>, catalogue: &Catalogue, viewport: Rect) {
    harness
        .get_by_label(catalogue.text("attachment.open_panels"))
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    for (field, value) in FIELDS {
        let input = harness.get_by_role_and_label(
            Role::TextInput,
            catalogue.text(&format!("attachment.{field}")),
        );
        let rect = input.rect();
        assert!(input.is_focused(), "{field} lost focus");
        assert!(
            viewport.contains_rect(rect),
            "{field} outside {viewport:?} at {rect:?}"
        );
        assert!(rect.width() >= 96.0, "{field} too narrow at {rect:?}");
        harness
            .input_mut()
            .events
            .push(egui::Event::Text(value.to_owned()));
        harness.run();
        harness.key_press(Key::Tab);
        harness.run();
    }
    let preview =
        harness.get_by_role_and_label(Role::Button, catalogue.text("attachment.inspect_panels"));
    assert!(preview.is_focused() && viewport.contains_rect(preview.rect()));
    harness.key_press(Key::Space);
    harness.run();
}

pub(super) fn inspect_shop(
    harness: &mut Harness<'_, crate::Fixture>,
    catalogue: &Catalogue,
    viewport: Rect,
) -> Result<(), String> {
    let shop = catalogue.text("attachment.shop_alt");
    let location = catalogue.text("attachment.location_alt");
    let label = |key| catalogue.text(key);
    let group = harness.get_by_role_and_label(Role::Group, shop);
    group.get_by_label(label("attachment.zoom_in")).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let group = harness.get_by_role_and_label(Role::Group, shop);
    let toggle = group.get_by_label(label("attachment.zoom_out"));
    assert!(toggle.is_focused() && viewport.contains_rect(toggle.rect()));
    let image = group.get_by_role_and_label(Role::Image, shop).rect();
    assert_eq!(image.size(), egui::vec2(1100., 600.));
    let offset = image.min - toggle.rect().min;
    for action in ["attachment.pan_right", "attachment.pan_down"] {
        harness.key_press(Key::Tab);
        harness.run();
        let group = harness.get_by_role_and_label(Role::Group, shop);
        let button = group.get_by_role_and_label(Role::Button, label(action));
        assert!(button.is_focused(), "{action} lost focus");
        assert!(
            viewport.contains_rect(button.rect()),
            "{action} outside {viewport:?} at {:?}",
            button.rect()
        );
        harness.key_press(Key::Space);
        harness.run();
        crate::captures::texture(harness, shop)?;
    }
    let group = harness.get_by_role_and_label(Role::Group, shop);
    let position = group.get_by_role_and_label(Role::Image, shop).rect().min
        - group.get_by_label(label("attachment.zoom_out")).rect().min;
    assert!(
        position.x < offset.x && position.y < offset.y,
        "{offset:?} to {position:?}"
    );
    let other = harness.get_by_role_and_label(Role::Group, location);
    assert_eq!(
        other
            .get_by_role_and_label(Role::Image, location)
            .rect()
            .size(),
        egui::vec2(148., 50.)
    );
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_6_q_editor_r_ui_17_q_automated_r_ui_17a_q_tree__tab_through_the_outline_and_pan_the_shop()
-> Result<(), String> {
    let size = egui::vec2(800., 640.);
    for (theme, zoom, language, catalogue) in [
        (
            Theme::Dark,
            0.8,
            UiLanguage::English,
            Catalogue::english().unwrap(),
        ),
        (
            Theme::Light,
            1.0,
            UiLanguage::English,
            Catalogue::english().unwrap(),
        ),
        (
            Theme::HighContrast,
            2.0,
            UiLanguage::German,
            Catalogue::german().unwrap(),
        ),
    ] {
        let mut harness = crate::configured_shell(size, theme, zoom)?;
        let shell = &mut harness.state_mut().shell;
        shell.receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(theme, false).with_ui_language(language),
        ));
        shell.receive(BackgroundEvent::ReportsLoaded {
            reports: Vec::new(),
            selected: None,
        });
        shell.show_manual();
        harness.run();
        let viewport = Rect::from_min_size(egui::Pos2::ZERO, size / zoom);
        enter_outline(&mut harness, &catalogue, viewport);
        let Some(ManualCommand::Inspect(request)) =
            harness.state_mut().shell.manual_mut().take_command()
        else {
            panic!("Expected a local inspection")
        };
        let (ticket, _, panels) = request.into_parts();
        let raster = ImageRaster::new(720, 320, vec![0xff12_3456; 720 * 320]).unwrap();
        harness
            .state_mut()
            .shell
            .receive(BackgroundEvent::PanelsInspected {
                ticket,
                result: Ok(Box::new(panels.preview(&raster).unwrap())),
            });
        harness.run();
        inspect_shop(&mut harness, &catalogue, viewport)?;
    }
    Ok(())
}
