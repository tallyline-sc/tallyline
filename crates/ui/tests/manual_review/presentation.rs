// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Visual and keyboard contracts for comparing a manual value with its reference.

use super::{paint_text, support, symbol_paint};
use egui::{Context, FullOutput, Key, Pos2, RawInput, Rect, Shape};
use tallyline_egui::{Density, Motion, Theme, symbols};
use tallyline_reporting::api::model::ReviewField;
use tallyline_ui::api;
use tallyline_ui::api::model::ManualReviewState;
use tallyline_ui::api::{Catalogue, DialogPresenter};

const THEMES: [Theme; 3] = [Theme::Dark, Theme::Light, Theme::HighContrast];

fn context(theme: Theme) -> std::io::Result<Context> {
    let context = Context::default();
    api::configure_fonts(&context, support::fonts()?);
    tallyline_egui::apply_theme(&context, theme, Density::Comfortable, Motion::Reduced);
    Ok(context)
}

#[test]
fn deviations_and_missing_references_have_distinct_marks_in_every_theme() {
    let catalogue = Catalogue::english().expect("English messages");
    for theme in THEMES {
        let context = context(theme).expect("bundled fonts");
        for (fixture, label, icon, stroke, fill) in [
            (
                support::review(),
                "review.major",
                symbols::ALERT_OCTAGON,
                "deviation-major-fg",
                "deviation-major-badge-bg",
            ),
            (
                support::review_prices("100.01", "100"),
                "review.minor",
                symbols::ARROWS_RIGHT_LEFT,
                "deviation-minor-fg",
                "deviation-minor-bg",
            ),
            (
                support::without_prior(),
                "manual.no_reference",
                symbols::DATABASE_QUESTION,
                "no-reference-fg",
                "no-reference-bg",
            ),
        ] {
            let (review, snapshot) = fixture.expect("review fixture");
            let mut state = ManualReviewState::default();
            state.received(review, snapshot);
            let mut output = context.run_ui(RawInput::default(), |ui| {
                assert!(api::show_manual_review(ui, &mut state, &catalogue, theme).is_none());
            });
            output.textures_delta.clear();
            let drawn = |label| {
                output
                    .shapes
                    .iter()
                    .filter_map(paint_text::shape)
                    .any(|text| text.galley.job.text == label)
            };
            assert!(drawn(catalogue.text(label)), "{theme:?} {label}");
            let (_, colour) = symbol_paint::find(&output, icon).expect("deviation mark");
            assert_eq!(colour, theme.palette().color(stroke).expect("foreground"));
            assert!(symbol_paint::find(&output, symbols::EYE_QUESTION).is_none());
            let background = theme.palette().color(fill).expect("deviation colour");
            assert!(
                output.shapes.iter().any(|shape| matches!(&shape.shape,
                Shape::Rect(frame) if frame.fill == background)),
                "{theme:?} {fill}"
            );
            if icon == symbols::DATABASE_QUESTION {
                let border = theme
                    .palette()
                    .color("no-reference-border")
                    .expect("outline");
                assert!(
                    output
                        .shapes
                        .iter()
                        .filter(|shape| matches!(&shape.shape,
                    Shape::LineSegment { stroke, .. } if stroke.color == border))
                        .count()
                        > 4,
                    "Missing dashed outline in {theme:?}"
                );
            }
        }
    }
}

#[test]
fn manual_reference_ages_use_readable_units_at_the_update_time() {
    use tallyline_reference_data::api::model::UexEnvironment;
    use tallyline_shared_kernel::api::model::Timestamp;
    use tallyline_ui::api::model::BackgroundEvent;

    let (review, snapshot) = support::review().expect("dated prior");
    let report = review.report();
    let mut shell = api::ShellState::default();
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report.clone()],
        selected: Some(report.id()),
    });
    shell.receive(BackgroundEvent::ReferenceUpdated {
        live: snapshot,
        ptu: support::empty_snapshot(UexEnvironment::Ptu).expect("empty test environment"),
        observed_at: Timestamp::from_seconds(900 + 3 * 86_400),
    });
    let catalogue = Catalogue::english().expect("English messages");
    let mut output =
        context(Theme::Dark)
            .expect("bundled fonts")
            .run_ui(RawInput::default(), |ui| {
                api::show_manual_editor(ui, &mut shell, &catalogue);
            });
    output.textures_delta.clear();
    assert!(
        output
            .shapes
            .iter()
            .filter_map(paint_text::shape)
            .any(|text| text.galley.job.text == "UEX reference: 100 per SCU · 0 SCU · Status code: 3 · Age at last update: 3 days")
    );
}

#[test]
fn averages_and_expired_references_keep_major_warnings_without_inventing_a_terminal_age_or_minor() {
    let catalogue = Catalogue::english().expect("English messages");
    let theme = Theme::Dark;
    let context = context(theme).expect("bundled fonts");
    for (fixture, average, major) in [
        (support::average("101"), true, false),
        (support::average("200"), true, true),
        (support::outdated("101"), false, false),
        (support::outdated("200"), false, true),
    ] {
        let (review, snapshot) = fixture.expect("review");
        let mut state = ManualReviewState::default();
        state.received(review, snapshot);
        let mut output = context.run_ui(RawInput::default(), |ui| {
            assert!(api::show_manual_review(ui, &mut state, &catalogue, theme).is_none());
        });
        output.textures_delta.clear();
        let drawn = |label: &str| {
            output
                .shapes
                .iter()
                .filter_map(paint_text::shape)
                .any(|text| text.galley.job.text.contains(label))
        };
        assert_eq!(drawn("Commodity average: 100"), average);
        assert_eq!(drawn("age at review"), !average);
        assert_eq!(drawn("16 days"), !average);
        assert_eq!(
            symbol_paint::find(&output, symbols::HISTORY).is_some(),
            !average
        );
        assert_eq!(drawn("No terminal reference"), average && !major);
        assert_eq!(drawn("Difference:"), !average || major);
        assert_eq!(
            symbol_paint::find(&output, symbols::ALERT_OCTAGON).is_some(),
            major
        );
        assert_eq!(drawn("Confirmation required"), major);
        assert!(symbol_paint::find(&output, symbols::ARROWS_RIGHT_LEFT).is_none());
    }
}

fn visible(output: &FullOutput, viewport: Rect, label: &str) -> bool {
    output.shapes.iter().any(|shape| {
        paint_text::shape(shape).is_some_and(|text| {
            text.galley.job.text == label
                && shape
                    .clip_rect
                    .intersect(viewport)
                    .contains_rect(text.galley.rect.translate(text.pos.to_vec2()))
        })
    })
}

#[test]
fn zoomed_confirmation_keeps_price_and_actions_visible_while_paging_evidence() {
    let catalogue = Catalogue::english().expect("English messages");
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 320.0));
    for theme in THEMES {
        let context = context(theme).expect("bundled fonts");
        context.set_zoom_factor(2.0);
        let (review, snapshot) = support::review().expect("review fixture");
        let field = ReviewField::Price(review.report().rows().first().expect("price row").id());
        let mut state = ManualReviewState::default();
        state.received(review, snapshot);
        let mut presenter = DialogPresenter::default();
        presenter.open_manual_confirmation(&state, field);
        let mut draw = |events| {
            let input = RawInput {
                screen_rect: Some(viewport),
                events,
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                let decision =
                    presenter.show_manual_confirmation(ui.ctx(), &state, &catalogue, theme, |ui| {
                        egui::ScrollArea::horizontal().show(ui, |ui| {
                            ui.allocate_space(egui::vec2(920.0, 420.0));
                        });
                        ui.label("End of evidence");
                    });
                assert!(decision.is_none(), "Reading evidence must never approve");
            });
            output.textures_delta.clear();
            output
        };
        for _ in 0..3 {
            draw(Vec::new());
        }
        let mut output = draw(Vec::new());
        assert_eq!(context.pixels_per_point(), 2.0);
        let press = |key| {
            vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]
        };
        for (key, destination) in [
            (Key::PageDown, "End of evidence"),
            (Key::PageUp, catalogue.text("review.approval_scope")),
        ] {
            for _ in 0..10 {
                for label in [
                    "Price · commodity 42",
                    "200 per SCU",
                    "Approve this exact value",
                    "Cancel",
                ] {
                    assert!(
                        visible(&output, viewport, label),
                        "Clipped {label} in {theme:?}"
                    );
                }
                if visible(&output, viewport, destination) {
                    break;
                }
                draw(press(key));
                output = draw(Vec::new());
            }
            assert!(
                visible(&output, viewport, destination),
                "Keyboard paging {key:?} in {theme:?}"
            );
        }
    }
}
