// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive UEX notices for the shell and report environment.

use std::error::Error;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_game::api::model::GameEnvironment;
use tallyline_reporting::api::model::{Report, ReportId, ReportKey};
use tallyline_shared_kernel::api::model::{TerminalId, Timestamp, TradeSide};
use tallyline_ui::api::model::BackgroundEvent;

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_8__the_editor_shows_the_draft_notice_separately_from_the_global_summary()
-> Result<(), Box<dyn Error>> {
    let mut harness = super::shell(egui::vec2(1100., 960.))?;
    let id = ReportId(21);
    let key = ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Ptu)?;
    let report = Report::manual(id, key, Timestamp::from_seconds(100), Some("4.10.2"))?;
    let text = "<b>PTU</b> https://example.invalid/";
    let ptu = format!("{text}{}", "\u{00e9}".repeat(300));
    let expected: String = ptu.chars().take(280).collect();
    let state = &mut harness.state_mut().shell;
    state.receive(super::age::staff_event("Live guidance", &ptu)?);
    state.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report],
        selected: Some(id),
    });
    state.show_manual();
    harness.run();
    let notice = harness.get_by_role_and_label(Role::Label, &expected);
    assert!(
        !notice
            .accesskit_node()
            .data()
            .supports_action(egui::accesskit::Action::Click)
    );
    assert!(notice.rect().top() > harness.get_by_label("Game environment").rect().bottom());
    assert!(notice.rect().bottom() < harness.get_by_label("Live guidance").rect().top());
    assert!(harness.query_by_label(&ptu).is_none());
    assert_eq!(
        harness.state().shell.references().channel(),
        GameEnvironment::Live
    );
    harness.state_mut().shell.show_settings();
    harness.run();
    assert!(harness.query_by_label(&expected).is_none());
    assert!(harness.query_by_label("Live guidance").is_some());
    Ok(())
}

#[test]
fn replacing_a_notice_does_not_hide_the_focused_price_at_double_scale() -> Result<(), Box<dyn Error>>
{
    use tallyline_shared_kernel::api::model::CommodityId;
    use tallyline_ui::api::Catalogue;
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage, UiScale};

    for theme in [Theme::Light, Theme::Dark, Theme::HighContrast] {
        let mut harness = super::configured_shell(egui::vec2(800., 640.), theme, 1.)?;
        let settings = AppSettings::from_persisted(theme, true)
            .with_ui_language(UiLanguage::German)
            .with_ui_scale(UiScale::Percent200);
        let id = ReportId(21);
        let key = ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live)?;
        let mut report = Report::manual(id, key, Timestamp::from_seconds(100), Some("4.10.2"))?;
        report.add_commodity(CommodityId(42))?;
        let shell = &mut harness.state_mut().shell;
        shell.receive(BackgroundEvent::SettingsLoaded(settings));
        shell.receive(super::age::staff_event("Check", "Other")?);
        shell.receive(BackgroundEvent::ReportsLoaded {
            reports: vec![report],
            selected: Some(id),
        });
        shell.show_manual();
        harness.run();
        let catalogue = Catalogue::german()?;
        let price = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
        harness
            .get_by_role_and_label(Role::TextInput, &price)
            .focus();
        harness.run();
        let field = harness.get_by_role_and_label(Role::TextInput, &price);
        assert!(field.is_focused());
        let target = field.accesskit_node().id();
        for text in ["Check this price. ".repeat(20), String::new()] {
            harness
                .state_mut()
                .shell
                .receive(super::age::staff_event(&text, "Other")?);
            harness.run();
            let input = harness.get_by_role_and_label(Role::TextInput, &price);
            assert!(input.is_focused());
            assert_eq!(input.accesskit_node().id(), target);
            assert!(
                crate::input_frame_paint::visible(&harness, input.rect()),
                "{theme:?} {:?}",
                input.rect()
            );
            assert!(
                harness
                    .state_mut()
                    .shell
                    .manual_mut()
                    .take_command()
                    .is_none()
            );
        }
    }
    Ok(())
}

#[test]
fn a_new_capture_keeps_the_chosen_notice_and_the_visible_search_while_typing()
-> Result<(), Box<dyn Error>> {
    let mut harness = super::shell(egui::vec2(800., 640.))?;
    let state = &mut harness.state_mut().shell;
    state.receive(super::age::staff_event("Live guidance", "Test guidance")?);
    state.receive(BackgroundEvent::ReportsLoaded {
        reports: Vec::new(),
        selected: None,
    });
    state.show_manual();
    harness.run();
    assert_eq!(harness.get_all_by_label("Live guidance").count(), 1);
    assert!(harness.query_by_label("Test guidance").is_none());
    harness.get_by_label("PTU").click();
    harness.run();
    assert!(harness.query_by_label("Test guidance").is_some());
    harness.get_by_label("Search terminals").focus();
    harness.run();
    harness.get_by_label("Search terminals").type_text("Orbit");
    harness.run();
    let multiline = "Check\n".repeat(40);
    harness
        .state_mut()
        .shell
        .receive(super::age::staff_event("Live guidance", &multiline)?);
    harness.run();
    let input = harness.get_by_label("Search terminals");
    assert!(input.is_focused());
    assert_eq!(input.value().as_deref(), Some("Orbit"));
    assert!(
        crate::input_frame_paint::visible(&harness, input.rect()),
        "{:?}",
        input.rect()
    );
    harness.get_by_label("LIVE").focus();
    harness.run();
    harness.get_by_label("LIVE").click();
    harness.run();
    assert_eq!(harness.get_all_by_label("Live guidance").count(), 2);
    assert!(harness.query_by_label(&multiline).is_none());
    harness
        .state_mut()
        .shell
        .receive(super::age::staff_event("   ", "Test guidance")?);
    harness.run();
    assert!(harness.query_by_label("Live guidance").is_none());
    assert!(harness.query_by_label("Test guidance").is_none());
    Ok(())
}

#[test]
fn a_newer_draft_context_replaces_the_editor_notice_without_selecting_another_draft()
-> Result<(), Box<dyn Error>> {
    let mut harness = super::shell(egui::vec2(1100., 960.))?;
    let id = ReportId(21);
    let key = ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live)?;
    let mut report = Report::manual(id, key, Timestamp::from_seconds(100), Some("4.10.2"))?;
    let state = &mut harness.state_mut().shell;
    state.receive(super::age::staff_event("Live guidance", "Test guidance")?);
    state.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report.clone()],
        selected: Some(id),
    });
    state.show_manual();
    harness.run();
    assert_eq!(harness.get_all_by_label("Live guidance").count(), 2);
    let revised = ReportKey::new(TerminalId(12), TradeSide::Sell, GameEnvironment::Ptu)?;
    report.change_key(revised)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ReportsLoaded {
            reports: vec![report],
            selected: None,
        });
    harness.run();
    assert_eq!(
        harness.state().shell.manual().selected().map(Report::key),
        Some(revised)
    );
    assert!(harness.query_by_label("Test guidance").is_some());
    assert_eq!(harness.get_all_by_label("Live guidance").count(), 1);
    Ok(())
}

#[test]
fn the_global_summary_has_one_painted_line_at_double_scale() -> Result<(), Box<dyn Error>> {
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage, UiScale};

    for theme in [Theme::Light, Theme::Dark, Theme::HighContrast] {
        let mut harness = super::configured_shell(egui::vec2(800., 640.), theme, 1.)?;
        let settings = AppSettings::from_persisted(theme, true)
            .with_ui_language(UiLanguage::German)
            .with_ui_scale(UiScale::Percent200);
        let text = "Check market values\nhttps://example.invalid/".repeat(5);
        let shell = &mut harness.state_mut().shell;
        shell.receive(BackgroundEvent::SettingsLoaded(settings));
        shell.receive(super::age::staff_event(&text, "Other")?);
        harness.run();
        let notice = harness.get_by_role_and_label(Role::Label, &text);
        assert!(
            !notice
                .accesskit_node()
                .data()
                .supports_action(egui::accesskit::Action::Click)
        );
        let (clip, label) = harness
            .output()
            .shapes
            .iter()
            .find_map(|shape| {
                let egui::Shape::Text(label) = &shape.shape else {
                    return None;
                };
                (label.galley.text() == text).then_some((shape.clip_rect, label))
            })
            .ok_or("missing global staff text")?;
        assert_eq!(label.galley.rows.len(), 1);
        assert!(label.galley.elided);
        let painted = label.galley.rect.translate(label.pos.to_vec2());
        assert!(
            clip.contains_rect(painted),
            "{theme:?} {clip:?} {painted:?}"
        );
        assert!(
            harness
                .ctx
                .input(|input| input.content_rect())
                .contains_rect(painted)
        );
    }
    Ok(())
}
