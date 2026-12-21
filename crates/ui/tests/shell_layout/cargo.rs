// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only container sizes in the magnified report editor.

use super::{Fixture, age, translation};
use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, Role, Shape, TouchPhase};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::error::Error;
use std::num::NonZeroU8;
use tallyline_game::api::model::GameEnvironment;
use tallyline_reference_data::api::model::{
    EndpointData, PricePrior, PriorProvenance, PriorValues, TerminalPriors,
};
use tallyline_reporting::api::model::{Report, ReportId, ReportKey};
use tallyline_shared_kernel::api::model::{
    CommodityId, ContainerSize, TerminalId, Timestamp, TradeSide,
};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage, UiScale};

fn editor(theme: Theme, language: UiLanguage) -> Result<Harness<'static, Fixture>, Box<dyn Error>> {
    let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, 1.0)?;
    let settings = AppSettings::from_persisted(theme, true)
        .with_ui_language(language)
        .with_ui_scale(UiScale::Percent200);
    let id = ReportId(1);
    let key = ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live)?;
    let mut report = Report::manual(id, key, Timestamp::from_seconds(100), Some("4.10.2"))?;
    report.add_commodity(CommodityId(42))?;
    let prior = PricePrior::new(
        CommodityId(42),
        key.side(),
        PriorValues {
            price: "100".parse()?,
            stock: "0".parse()?,
            status: NonZeroU8::new(3),
            container_sizes: ContainerSize::ALL.to_vec(),
        },
        PriorProvenance {
            game_version: "4.10.2".to_owned(),
            modified_at: Timestamp::from_seconds(119),
        },
    )?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(settings));
    shell.receive(age::cached_event(EndpointData::TerminalPriors(
        TerminalPriors::new(key.terminal(), vec![prior])?,
    ))?);
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report],
        selected: Some(id),
    });
    shell.show_manual();
    harness.run();
    Ok(harness)
}

fn fully_visible(harness: &Harness<'_, Fixture>, text: &str) -> bool {
    harness.output().shapes.iter().any(|shape| {
        let Shape::Text(label) = &shape.shape else {
            return false;
        };
        let painted = label.galley.rect.translate(label.pos.to_vec2());
        label.galley.text() == text
            && !label.galley.elided
            && shape.clip_rect.contains_rect(painted)
            && harness.ctx.content_rect().contains_rect(painted)
    })
}

#[test]
fn size_labels_name_the_commodity_and_fit_at_double_scale() -> Result<(), Box<dyn Error>> {
    let manual = include_str!("../../languages/de-DE/manual.ftl");
    let german = Catalogue::german()?;
    let sizes = "1, 2, 4, 8, 16, 24, 32";
    let omitted = translation::german(manual, "manual-sizes_omitted", &[("commodity", "42")])
        .ok_or("German omission label")?;
    let age = format!("{} 1 Sekunde", german.text("reference.age"));
    let reference = translation::german(
        manual,
        "manual-sizes_reference",
        &[
            ("commodity", "42"),
            ("source", german.text("manual.reference")),
            ("sizes", sizes),
            ("age", &age),
        ],
    )
    .ok_or("German sizes")?;
    for (language, labels) in [
        (
            UiLanguage::English,
            [
                "Container sizes for commodity 42 · Not sent – manual entry",
                "Sizes for commodity 42 · UEX reference · 1, 2, 4, 8, 16, 24, 32 SCU · Age at last update: 1 second",
            ],
        ),
        (UiLanguage::German, [omitted.as_str(), reference.as_str()]),
    ] {
        let catalogue = Catalogue::for_system(language)?;
        let status = format!("{} 42", catalogue.text("manual.status_for"));
        for theme in [Theme::Light, Theme::Dark, Theme::HighContrast] {
            let mut harness = editor(theme, language)?;
            harness
                .get_by_role_and_label(Role::TextInput, &status)
                .focus();
            harness.run();
            let input = harness
                .get_by_role_and_label(Role::TextInput, &status)
                .rect();
            harness.hover_at(input.center());
            for text in labels {
                harness.get_by_role_and_label(Role::Label, text);
                for _ in 0..12 {
                    if fully_visible(&harness, text) {
                        break;
                    }
                    harness.event(Event::MouseWheel {
                        unit: MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -24.0),
                        phase: TouchPhase::Move,
                        source: MouseWheelSource::Unknown,
                        modifiers: Modifiers::NONE,
                    });
                    harness.run();
                }
                assert!(fully_visible(&harness, text), "{theme:?} {text}");
            }
        }
    }
    Ok(())
}
