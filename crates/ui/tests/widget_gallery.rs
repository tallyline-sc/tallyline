// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Offline gallery exercises with production widgets and their accessible names.

#[path = "resources/fonts.rs"]
mod fonts;
#[path = "../examples/widget_gallery/gallery.rs"]
mod gallery;
#[path = "resources/paint.rs"]
mod paint;

use egui_kittest::kittest::{NodeT, Queryable};
use gallery::Gallery;
use tallyline_egui::Theme;
use tallyline_ui::api::Catalogue;
use tallyline_workflows::api::model::UiScale;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn gallery() -> TestResult<egui_kittest::Harness<'static, Gallery>> {
    let mut fonts = Some(fonts::font_files()?);
    Ok(egui_kittest::Harness::builder()
        .with_size(egui::vec2(800., 640.))
        .build_ui_state(
            move |ui, gallery: &mut Gallery| {
                if let Some(files) = fonts.take() {
                    tallyline_ui::api::configure_fonts(ui.ctx(), files);
                }
                gallery.show(ui);
            },
            Gallery::new()?,
        ))
}

#[test]
fn edits_wait_for_local_completion_and_reset_discards_only_the_example() -> TestResult {
    let mut harness = gallery()?;
    let catalogue = Catalogue::english()?;
    harness.run();
    harness.get_by_label(catalogue.text("gallery.hold")).click();
    harness.run();
    let price = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
    let field = harness.get_by_role_and_label(egui::Role::TextInput, &price);
    assert_eq!(field.value().as_deref(), Some("200"));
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
    harness.get_by_label(catalogue.text("manual.working"));
    harness.get_by_label(catalogue.text("gallery.hold")).focus();
    harness.run();
    harness.key_press(egui::Key::Space);
    harness.run();
    assert!(
        harness
            .query_by_label(catalogue.text("manual.working"))
            .is_none()
    );
    let saved = harness.get_by_role_and_label(egui::Role::TextInput, &price);
    assert_eq!(saved.value().as_deref(), Some("228"));
    assert!(
        saved
            .accesskit_node()
            .data()
            .description()
            .is_some_and(|text| text.contains(catalogue.text("review.required")))
    );
    harness
        .get_by_label(catalogue.text("gallery.reset"))
        .click();
    harness.run();
    assert_eq!(
        harness
            .get_by_role_and_label(egui::Role::TextInput, &price)
            .value()
            .as_deref(),
        Some("200")
    );
    Ok(())
}

fn activate(harness: &mut egui_kittest::Harness<'_, Gallery>, target: &str) {
    harness.get_by_label(target).focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
}

#[test]
fn withdrawal_is_previewed_locally_and_reset_clears_the_intent() -> TestResult {
    let mut harness = gallery()?;
    let catalogue = Catalogue::english()?;
    harness.run();
    activate(&mut harness, "200%");
    activate(&mut harness, catalogue.text("gallery.withdrawal"));
    let preview = catalogue.text("gallery.preview_withdraw");
    assert!(harness.query_by_label(preview).is_none());
    activate(&mut harness, "Withdraw row 1 from submission 9 at UEX");
    let notice = harness.get_by_label(preview);
    assert_eq!(
        notice.accesskit_node().live(),
        egui::accesskit::Live::Polite
    );
    let reset = harness.get_by_label(catalogue.text("gallery.reset"));
    assert!(reset.is_focused());
    assert!(
        harness
            .ctx
            .content_rect()
            .contains_rect(reset.rect().union(notice.rect()))
    );
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(harness.query_by_label(preview).is_none());
    activate(&mut harness, catalogue.text("gallery.partial"));
    harness.get_by_label("Select row 53 from submission 89");
    activate(&mut harness, catalogue.text("gallery.recovery"));
    harness.get_by_label(catalogue.text("queue.title"));
    assert!(
        harness
            .query_by_label(catalogue.text("gallery.hold"))
            .is_none()
    );
    Ok(())
}

#[test]
fn price_decision_and_dialogue_return_stay_visible_after_language_and_scale_changes() -> TestResult
{
    for (theme, name) in [
        (Theme::Dark, "settings.dark"),
        (Theme::Light, "settings.light"),
        (Theme::HighContrast, "settings.high_contrast"),
    ] {
        for german in [false, true] {
            for zoom in UiScale::ALL {
                for (density, spacing) in [("gallery.compact", 4.), ("gallery.comfortable", 8.)] {
                    check_decision(theme, name, german, zoom, density, spacing)?;
                }
            }
        }
    }
    Ok(())
}

fn check_decision(
    theme: Theme,
    name: &str,
    german: bool,
    zoom: UiScale,
    density: &str,
    spacing: f32,
) -> TestResult {
    let mut harness = gallery()?;
    harness.run();
    let mut catalogue = Catalogue::english()?;
    if german {
        activate(&mut harness, catalogue.text("settings.language_german"));
        catalogue = Catalogue::german()?;
    }
    activate(&mut harness, catalogue.text(name));
    activate(&mut harness, catalogue.text(density));
    let style = harness.ctx.global_style();
    assert_eq!(style.spacing.item_spacing, egui::vec2(8., spacing));
    assert_eq!(
        Some(style.visuals.panel_fill),
        theme.palette().color("surface-1")
    );
    activate(&mut harness, &format!("{}%", zoom.percent()));
    assert_eq!(harness.ctx.zoom_factor(), f32::from(zoom.percent()) / 100.);
    let trigger = format!("{} 42", catalogue.text("review.confirm_price"));
    harness.key_press(egui::Key::F8);
    harness.run();
    for key in [egui::Key::Enter, egui::Key::Escape] {
        let focused = harness.get_by_label(&trigger);
        assert!(focused.is_focused(), "{trigger} {key:?} {zoom:?}");
        paint::focus(&harness, &trigger, focused.rect(), theme)?;
        harness.key_press(egui::Key::Enter);
        harness.run();
        let cancel = catalogue.text("review.cancel");
        let button = harness.get_by_label(cancel);
        assert!(button.is_focused());
        paint::focus(&harness, cancel, button.rect(), theme)?;
        harness.key_press(key);
        harness.run();
    }
    let returned = harness.get_by_label(&trigger);
    assert!(returned.is_focused());
    paint::focus(&harness, &trigger, returned.rect(), theme)?;
    Ok(())
}

#[test]
fn stale_prices_keep_their_source_and_omissions_across_language_changes() -> TestResult {
    let mut harness = gallery()?;
    harness.run();
    let english = Catalogue::english()?;
    activate(&mut harness, english.text("gallery.stale"));
    for catalogue in [english, Catalogue::german()?] {
        let price = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
        let field = harness.get_by_role_and_label(egui::Role::TextInput, &price);
        assert_eq!(field.value().as_deref(), Some("101"));
        let description = field
            .accesskit_node()
            .data()
            .description()
            .ok_or("Missing reference")?;
        assert!(!description.contains(catalogue.text("review.minor")));
        assert!(!description.contains(catalogue.text("review.major")));
        for key in ["review.outdated", "review.difference", "review.age"] {
            assert!(
                description.contains(catalogue.text(key)),
                "{description} missing {key}"
            );
        }
        let status = format!("{} 42", catalogue.text("manual.status_for"));
        let omitted = harness.get_by_role_and_label(egui::Role::TextInput, &status);
        assert_eq!(omitted.value().as_deref(), Some(""));
        activate(&mut harness, catalogue.text("settings.language_german"));
    }
    Ok(())
}

#[test]
fn explicit_approval_is_local_and_does_not_survive_reset() -> TestResult {
    let mut harness = gallery()?;
    let catalogue = Catalogue::english()?;
    harness.run();
    harness.key_press(egui::Key::F8);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Tab);
    harness.run();
    assert!(
        harness
            .get_by_label(catalogue.text("review.approve"))
            .is_focused()
    );
    harness.key_press(egui::Key::Enter);
    harness.run();
    let price = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
    let confirmed = |harness: &egui_kittest::Harness<'_, Gallery>| {
        harness
            .get_by_role_and_label(egui::Role::TextInput, &price)
            .accesskit_node()
            .data()
            .description()
            .is_some_and(|text| text.contains(catalogue.text("review.confirmed")))
    };
    assert!(confirmed(&harness));
    let label = format!("{} 42", catalogue.text("review.confirm_status"));
    let next = harness.get_by_label(&label);
    assert!(next.is_focused());
    paint::focus(&harness, &label, next.rect(), Theme::Dark)?;
    assert!(
        harness
            .query_by_label(catalogue.text("review.approve"))
            .is_none()
    );
    activate(&mut harness, catalogue.text("settings.light"));
    assert!(confirmed(&harness));
    activate(&mut harness, catalogue.text("gallery.reset"));
    assert!(!confirmed(&harness));
    Ok(())
}
