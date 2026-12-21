// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Offline gallery exercises with production widgets and their accessible names.

#[path = "resources/fonts.rs"]
mod fonts;
#[path = "../examples/widget_gallery/gallery.rs"]
mod gallery;
#[path = "resources/paint.rs"]
mod paint;
#[path = "resources/translation.rs"]
mod translation;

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

#[test]
fn the_group_review_separates_gaps_partial_names_and_side_conflicts_in_both_languages() -> TestResult
{
    let mut harness = gallery()?;
    harness.run();
    let english = Catalogue::english()?;
    activate(&mut harness, english.text("gallery.group"));
    let german = |id, args: &[(&str, &str)]| {
        translation::german(include_str!("../languages/de-DE/review.ftl"), id, args)
            .ok_or("Missing German hint")
    };
    let expected = [
        [
            "Gap between pages 1 and 2",
            "Only partly visible · Argon (29)",
            "Not observed · Aluminum (28)",
            "Not observed, already in the draft · Hephaestanite (27)",
            "Listed on the opposite side · Iron (25)",
        ]
        .map(str::to_owned),
        [
            german("review-group_between", &[("first", "1"), ("second", "2")])?,
            german("review-group_partial", &[("name", "Argon (29)")])?,
            german("review-group_unobserved", &[("name", "Aluminum (28)")])?,
            german("review-group_entered", &[("name", "Hephaestanite (27)")])?,
            german("review-group_opposite", &[("name", "Iron (25)")])?,
        ],
    ];
    for (catalogue, hints) in [english, Catalogue::german()?].into_iter().zip(expected) {
        harness.get_by_label(catalogue.text("review.group_title"));
        harness.get_by_label(catalogue.text("review.group_incomplete"));
        for hint in hints {
            harness.get_by_label(&hint);
        }
        assert!(harness.query_by_role(egui::Role::TextInput).is_none());
        assert!(
            harness
                .query_by_label(catalogue.text("gallery.hold"))
                .is_none()
        );
        activate(&mut harness, catalogue.text("settings.language_german"));
    }
    Ok(())
}

#[test]
fn page_and_card_labels_keep_literal_numbers_and_competition_separate() -> TestResult {
    let mut harness = gallery()?;
    harness.run();
    let english = Catalogue::english()?;
    activate(&mut harness, english.text("gallery.group"));
    let source = include_str!("../languages/de-DE/review.ftl");
    let de = |id, args: &[(&str, &str)]| {
        translation::german(source, id, args).ok_or("Missing German observation label")
    };
    let expected = [
        [
            "Page 1 · Card 1 · Gold (42)",
            "Price · 4,800 aUEC/SCU",
            "Stock · 657 SCU",
            "Page 2 · Card 1 · Iron (25)",
            "Price · Multiple readings",
            "Stock · 0 SCU",
        ]
        .map(str::to_owned),
        [
            de(
                "review-card_position",
                &[("page", "1"), ("card", "1"), ("name", "Gold (42)")],
            )?,
            de("review-card_price", &[("value", "4.800")])?,
            de("review-card_stock", &[("value", "657")])?,
            de(
                "review-card_position",
                &[("page", "2"), ("card", "1"), ("name", "Iron (25)")],
            )?,
            de(
                "review-card_price_issue",
                &[("reason", &de("review-card_multiple", &[])?)],
            )?,
            de("review-card_stock", &[("value", "0")])?,
        ],
    ];
    for (catalogue, labels) in [english, Catalogue::german()?].into_iter().zip(expected) {
        for label in labels {
            harness.get_by_label(&label);
        }
        assert!(harness.query_by_role(egui::Role::TextInput).is_none());
        activate(&mut harness, catalogue.text("settings.language_german"));
    }
    Ok(())
}

#[test]
fn continuous_track_and_partial_cards_are_announced_independently() -> TestResult {
    use gallery::terminal;
    use tallyline_game::api::model::CaptureInstant;
    use tallyline_recognition::api::model::{
        LocationEvidence, NameEvidence, ScrollPage, ScrollThumb,
    };
    use tallyline_ui::api::{GroupReviewPanel, show_group_review};
    let draft = terminal::draft()?;
    let group = terminal::group(&[1, 2]).unwrap();
    let snapshot = terminal::snapshot_with(None)?;
    let context = terminal::context(&draft, &group, &snapshot).unwrap();
    let first = terminal::page(
        ScrollPage::new(
            terminal::capture(2),
            CaptureInstant::Certain(terminal::NOW),
            ScrollThumb::new(0, 50, 100),
        ),
        vec![
            (terminal::card(30.), NameEvidence::Complete("Gold")),
            (terminal::card(95.), NameEvidence::Complete("Gold")),
            (terminal::card(160.), NameEvidence::Uncertain("Iron")),
        ],
        &[
            ("6O5 SCU", 121., 36.),
            ("96705/SCU", 121., 52.),
            ("¤3.50/SCU", 121., 117.),
            ("?/SCU", 121., 181.),
        ],
        LocationEvidence::Complete("Depot"),
        terminal::pixel,
        "IN STOCK x",
    )
    .unwrap();
    let pages = [
        first,
        terminal::observed(1, 50, 100, "OUT OF STOCK x", "Iron").unwrap(),
    ];
    let review = tallyline_workflows::api::review_cargo(&context, &pages).unwrap();
    let panel = GroupReviewPanel::new(&review, &context).unwrap();
    let source = include_str!("../languages/de-DE/review.ftl");
    let de = |field, reason| {
        let issue = translation::german(source, reason, &[])?;
        translation::german(source, field, &[("reason", &issue)])
    };
    let german = [
        translation::german(source, "review-group_repeated", &[("name", "Gold (42)")]),
        de("review-card_price_issue", "review-card_currency"),
        de("review-card_stock_issue", "review-card_digits"),
        de("review-card_price_issue", "review-card_precision"),
        de("review-card_stock_issue", "review-card_missing"),
    ];
    let english = [
        "Multiple cards on one page · Gold (42)",
        "Price · Check the currency symbol",
        "Stock · Check the digits",
        "Price · Check the decimal places",
        "Stock · No reading",
    ];
    for (catalogue, labels) in [
        (Catalogue::english()?, english.map(Some)),
        (
            Catalogue::german()?,
            german.each_ref().map(Option::as_deref),
        ),
    ] {
        let mut files = Some(fonts::font_files()?);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(600., 900.))
            .build_ui(|ui| {
                if let Some(fonts) = files.take() {
                    tallyline_ui::api::configure_fonts(ui.ctx(), fonts);
                }
                show_group_review(ui, &catalogue, &panel);
            });
        harness.run();
        for key in [
            "review.group_full",
            "review.group_incomplete",
            "review.group_ambiguous",
            "review.group_unavailable",
        ] {
            harness.get_by_label(catalogue.text(key));
        }
        for label in labels {
            harness.get_by_label(label.ok_or("Missing card finding")?);
        }
    }
    Ok(())
}
