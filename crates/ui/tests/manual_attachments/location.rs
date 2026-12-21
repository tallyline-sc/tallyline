// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Voluntary location reading and stale reply rejection in the panel inspector.

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::convert::Infallible;
use tallyline_game::api::model::GameEnvironment;
use tallyline_reference_data::api::model::{
    CachedReference, EndpointData, Terminal, TerminalText, UexEnvironment,
};
use tallyline_reference_data::api::{ReferenceApplication, ReferenceDataCache};
use tallyline_shared_kernel::api::model::{ImageRaster, TerminalId, Timestamp};
use tallyline_ui::api::model::{BackgroundEvent, GameWitnessView};
use tallyline_ui::api::{Catalogue, ShellState};
use tallyline_workflows::api::model::{AppSettings, LocationHints};

#[derive(Default)]
struct Cache {
    change_ptu_only: bool,
    prices_updated: bool,
    updated_at: u64,
}

impl ReferenceDataCache for Cache {
    type Error = Infallible;

    fn load(&mut self) -> Result<Vec<CachedReference>, Self::Error> {
        let terminals = [5, 1, 3].map(|id| {
            Terminal::new(
                TerminalId(id),
                TerminalText {
                    name: "Cargo office".into(),
                    nickname: "Desk".into(),
                    display_name: format!("MIC-L{id}"),
                    location: if self.change_ptu_only && id == 3 {
                        "Test site".to_owned()
                    } else {
                        format!("Station {id}")
                    },
                },
                id != 3,
            )
        });
        let mut entries = vec![CachedReference::new(
            Timestamp::from_seconds(self.updated_at),
            EndpointData::Terminals(terminals.into()),
        )];
        if self.prices_updated {
            entries.push(CachedReference::new(
                Timestamp::from_seconds(99),
                EndpointData::Commodities(Vec::new()),
            ));
        }
        Ok(entries)
    }

    fn replace(&mut self, _: &CachedReference) -> Result<(), Self::Error> {
        Ok(())
    }
}

fn refresh(state: &mut ShellState) {
    publish(state, Cache::default());
}

fn publish(state: &mut ShellState, cache: Cache) {
    let Ok(data) = ReferenceApplication::load(cache, super::super::Fixed);
    state.receive(BackgroundEvent::ReferenceUpdated {
        live: data.snapshot(UexEnvironment::Live),
        ptu: data.snapshot(UexEnvironment::Ptu),
        observed_at: Timestamp::from_seconds(100),
    });
}

fn load_context(harness: &mut Harness<'_, ShellState>, catalogue: &Catalogue) {
    harness.get_by_label(catalogue.text("attachment.location_unavailable"));
    assert!(harness.state_mut().take_location_check().is_none());
    harness
        .state_mut()
        .receive(BackgroundEvent::SettingsLoaded(AppSettings::default()));
    harness
        .state_mut()
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    harness.run();
    harness.get_by_label(catalogue.text("attachment.location_cache"));
    refresh(harness.state_mut());
    harness.run();
    assert!(harness.state_mut().take_location_check().is_none());
}

fn mapping_changed(harness: &mut Harness<'_, ShellState>) {
    let mut witness = GameWitnessView::default();
    witness.settings.environment_mapping = witness
        .settings
        .environment_mapping
        .with_environment(GameEnvironment::Live, UexEnvironment::Ptu);
    harness
        .state_mut()
        .receive(BackgroundEvent::GameWitnessLoaded(witness));
    harness.run();
}

fn retry_and_remap(
    harness: &mut Harness<'_, ShellState>,
    catalogue: &Catalogue,
) -> Result<(), &'static str> {
    let check = catalogue.text("attachment.location_check");
    let suggestions = catalogue.text("attachment.location_suggestions");
    for (reading, message) in [
        (None, "attachment.location_unavailable"),
        (Some("private name"), "attachment.location_unknown"),
    ] {
        harness.get_by_label(check).click();
        harness.run();
        let request = harness
            .state_mut()
            .take_location_check()
            .ok_or("missing request")?;
        harness
            .state_mut()
            .receive(BackgroundEvent::LocationChecked {
                ticket: request.ticket(),
                hints: request.read(|_| reading.map(str::to_owned)),
            });
        harness.run();
        harness.get_by_label(catalogue.text(message));
        assert!(harness.query_by_label("private name").is_none());
    }
    harness.get_by_label(check).click();
    harness.run();
    let pending = harness
        .state_mut()
        .take_location_check()
        .ok_or("missing request")?;
    mapping_changed(harness);
    harness
        .state_mut()
        .receive(BackgroundEvent::LocationChecked {
            ticket: pending.ticket(),
            hints: pending.read(|_| Some("MIC-L1".to_owned())),
        });
    harness.run();
    assert!(harness.query_by_label(suggestions).is_none());
    harness.get_by_label(check).click();
    harness.run();
    let mapped = harness
        .state_mut()
        .take_location_check()
        .ok_or("missing request")?;
    let ticket = mapped.ticket();
    let hints = mapped.read(|_| Some("MIC-L1".to_owned()));
    assert_eq!(
        hints,
        LocationHints::Candidates(vec![TerminalId(1), TerminalId(3), TerminalId(5)])
    );
    harness
        .state_mut()
        .receive(BackgroundEvent::LocationChecked { ticket, hints });
    harness.run();
    harness.get_by_label(suggestions);
    harness
        .state_mut()
        .receive(BackgroundEvent::SettingsStopped(
            tallyline_ui::api::model::BackgroundFailure::SettingsUnavailable,
        ));
    harness.run();
    assert!(harness.query_by_label(suggestions).is_none());
    harness.get_by_label(catalogue.text("attachment.location_unavailable"));
    Ok(())
}

fn inspect(
    harness: &mut Harness<'_, ShellState>,
    catalogue: &Catalogue,
) -> Result<(), &'static str> {
    harness.run();
    super::open(harness, catalogue);
    let Some(tallyline_ui::api::model::ManualCommand::Inspect(inspection)) =
        harness.state_mut().manual_mut().take_command()
    else {
        return Err("Expected an explicit inspection");
    };
    let (ticket, _, selection) = inspection.into_parts();
    let image = ImageRaster::new(12, 10, vec![0xff12_3456; 120]).map_err(|_| "image")?;
    harness
        .state_mut()
        .receive(BackgroundEvent::PanelsInspected {
            ticket,
            result: selection
                .preview(&image)
                .map(Box::new)
                .map_err(tallyline_ui::api::model::InspectionFailure::Selection),
        });
    harness.run();
    Ok(())
}

#[test]
fn the_suggested_channel_needs_one_explicit_click_without_a_draft() {
    let catalogue = Catalogue::english().unwrap();
    let mut state = ShellState::default();
    let (_, report, _) = super::super::selected().unwrap();
    state.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report],
        selected: None,
    });
    let mut fonts = Some(super::super::fonts::font_files().unwrap());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1200.0, 3600.0))
        .build_ui_state(
            |ui, state| {
                if let Some(files) = fonts.take() {
                    tallyline_ui::api::configure_fonts(ui.ctx(), files);
                }
                tallyline_ui::api::show_manual_editor(ui, state, &catalogue);
            },
            state,
        );
    inspect(&mut harness, &catalogue).unwrap();
    harness
        .state_mut()
        .receive(BackgroundEvent::SettingsLoaded(AppSettings::default()));
    harness
        .state_mut()
        .receive(BackgroundEvent::GameWitnessLoaded(
            GameWitnessView::default(),
        ));
    refresh(harness.state_mut());
    harness.run();
    harness.get_by_label(catalogue.text("attachment.location_context"));
    harness
        .get_by_role_and_label(egui::Role::RadioButton, catalogue.text("reference.live"))
        .click();
    harness.run();
    harness.get_by_label(catalogue.text("attachment.location_check"));
    assert!(harness.state_mut().take_location_check().is_none());
    assert!(harness.state_mut().manual_mut().take_command().is_none());
    assert!(harness.state().manual().selected().is_none());
}

fn inspector<'a>(catalogue: &'a Catalogue) -> Result<Harness<'a, ShellState>, String> {
    let state = super::preview::prepared(12, 8)?;
    let mut harness = super::preview::editor(state, catalogue)?;
    inspect(&mut harness, catalogue)?;
    load_context(&mut harness, catalogue);
    Ok(harness)
}

#[test]
fn the_waiting_button_keeps_keyboard_focus_and_refuses_a_second_request() {
    let catalogue = Catalogue::english().unwrap();
    let mut harness = inspector(&catalogue).unwrap();
    let check = catalogue.text("attachment.location_check");
    harness.get_by_label(check).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let request = harness.state_mut().take_location_check().unwrap();
    let trigger = harness.get_by_label(check);
    assert!(trigger.is_focused());
    assert!(trigger.accesskit_node().is_disabled());
    assert!(trigger.accesskit_node().is_busy());
    harness.key_press(Key::Space);
    harness.run();
    assert!(harness.state_mut().take_location_check().is_none());
    harness
        .state_mut()
        .receive(BackgroundEvent::LocationChecked {
            ticket: request.ticket(),
            hints: request.read(|_| None),
        });
    harness.run();
    assert!(harness.get_by_label(check).is_focused());
}

#[test]
fn a_live_suggestion_survives_unrelated_publications_during_and_after_reading() {
    let catalogue = Catalogue::english().unwrap();
    let mut harness = inspector(&catalogue).unwrap();
    harness
        .get_by_label(catalogue.text("attachment.location_check"))
        .click();
    harness.run();
    let request = harness.state_mut().take_location_check().unwrap();
    publish(
        harness.state_mut(),
        Cache {
            prices_updated: true,
            ..Cache::default()
        },
    );
    harness
        .state_mut()
        .receive(BackgroundEvent::LocationChecked {
            ticket: request.ticket(),
            hints: request.read(|_| Some("MIC-L1".to_owned())),
        });
    harness.run();
    let suggestions = catalogue.text("attachment.location_suggestions");
    harness.get_by_label(suggestions);
    publish(
        harness.state_mut(),
        Cache {
            change_ptu_only: true,
            ..Cache::default()
        },
    );
    harness.run();
    harness.get_by_label(suggestions);
    publish(
        harness.state_mut(),
        Cache {
            updated_at: 1,
            ..Cache::default()
        },
    );
    harness.run();
    assert!(harness.query_by_label(suggestions).is_none());
}

#[test]
fn keyboard_location_check_preserves_the_report_and_rejects_late_answers() {
    for catalogue in [Catalogue::english().unwrap(), Catalogue::german().unwrap()] {
        let mut harness = inspector(&catalogue).unwrap();
        let original = harness.state().manual().selected().unwrap().clone();
        let check = catalogue.text("attachment.location_check");
        harness.get_by_label(check).focus();
        harness.run();
        harness.key_press(Key::Space);
        harness.run();
        let Some(request) = harness.state_mut().take_location_check() else {
            panic!("Expected an explicit local location check")
        };
        let ticket = request.ticket();
        harness.get_by_label(catalogue.text("attachment.location_waiting"));
        assert!(harness.state_mut().take_location_check().is_none());
        let hints = request.read(|image| {
            assert_eq!((image.width(), image.height()), (3, 5));
            Some("MIC-L1".to_owned())
        });
        assert_eq!(
            hints,
            LocationHints::Candidates(vec![TerminalId(1), TerminalId(5)])
        );
        harness
            .state_mut()
            .receive(BackgroundEvent::LocationChecked { ticket, hints });
        harness.run();
        let suggestions = catalogue.text("attachment.location_suggestions");
        harness.get_by_label(suggestions);
        for id in [1, 5] {
            let label = format!(
                "MIC-L{id} · Station {id} · {} {id}",
                catalogue.text("reference.id")
            );
            harness.get_by_label(&label);
        }
        harness.get_by_label(check).click();
        harness.run();
        let Some(second) = harness.state_mut().take_location_check() else {
            panic!("Expected a fresh request")
        };
        assert_ne!(ticket, second.ticket());
        publish(
            harness.state_mut(),
            Cache {
                updated_at: 1,
                ..Cache::default()
            },
        );
        harness
            .state_mut()
            .receive(BackgroundEvent::LocationChecked {
                ticket: second.ticket(),
                hints: second.read(|_| Some("MIC-L1".to_owned())),
            });
        harness.run();
        assert!(harness.query_by_label(suggestions).is_none());
        assert!(
            harness
                .query_by_label(catalogue.text("attachment.location_waiting"))
                .is_none()
        );
        retry_and_remap(&mut harness, &catalogue).unwrap();
        assert_eq!(harness.state().manual().selected(), Some(&original));
        assert!(harness.state_mut().manual_mut().take_command().is_none());
    }
}
