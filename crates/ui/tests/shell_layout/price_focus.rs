// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard focus and exact AccessKit input in the magnified manual editor.

use std::error::Error;

use egui::accesskit::{Action, Invalid, Live, Role};
use egui::{Key, Modifiers};
use tallyline_game::api::model::GameEnvironment;
use tallyline_reporting::api::ManualEdit;
use tallyline_reporting::api::model::{Report, ReportId, ReportKey};
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp, TradeSide};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, ManualCommand};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage, UiScale};

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_17_q_automated_r_ui_17a_q_tree__tab_commits_the_focused_accesskit_price_at_double_scale()
-> Result<(), Box<dyn Error>> {
    use egui_kittest::kittest::{NodeT, Queryable};

    let theme = Theme::HighContrast;
    let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, 1.0)?;
    let settings = AppSettings::from_persisted(theme, true)
        .with_ui_language(UiLanguage::German)
        .with_ui_scale(UiScale::Percent200);
    let id = ReportId(1);
    let key = ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live)?;
    let mut report = Report::manual(id, key, Timestamp::from_seconds(100), Some("4.10.2"))?;
    report.add_commodity(CommodityId(42))?;
    let row = report.add_commodity(CommodityId(43))?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(settings));
    shell.receive(super::age::reference_event()?);
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report],
        selected: Some(id),
    });
    shell.show_manual();
    harness.run();

    let catalogue = Catalogue::german()?;
    let stock = format!("{} 43 (SCU)", catalogue.text("manual.scu_for"));
    let price = format!("{} 43 (aUEC/SCU)", catalogue.text("manual.price_for"));
    harness
        .get_by_role_and_label(Role::TextInput, &stock)
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    let input = harness.get_by_role_and_label(Role::TextInput, &price);
    assert!(input.is_focused());
    assert!(!input.accesskit_node().is_read_only_or_disabled());
    assert!(
        input
            .accesskit_node()
            .data()
            .supports_action(Action::SetValue)
    );

    input.set_text_value_accesskit("1.2,3");
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        harness
            .state_mut()
            .shell
            .manual_mut()
            .take_command()
            .is_none()
    );
    let input = harness.get_by_role_and_label(Role::TextInput, &price);
    let node = input.accesskit_node().data();
    assert_eq!(node.invalid(), Some(Invalid::True));
    let issue_id = node.error_message().ok_or("Missing price error")?;
    let error = harness
        .query_by(|n| n.locate().0 == issue_id)
        .ok_or("Missing error node")?;
    assert_eq!(error.accesskit_node().role(), Role::Label);
    assert_eq!(error.accesskit_node().live(), Live::Polite);
    let issue = error
        .accesskit_node()
        .value()
        .ok_or("Missing translated price error")?;
    assert!(issue.contains("Ware 43") && issue.contains("Preis"));
    let other = format!("{} 42 (aUEC/SCU)", catalogue.text("manual.price_for"));
    for label in [&other, &stock] {
        let field = harness.get_by_role_and_label(Role::TextInput, label);
        assert!(field.accesskit_node().data().invalid().is_none());
        assert!(field.accesskit_node().data().error_message().is_none());
    }
    input.focus();
    harness.run();
    let input = harness.get_by_role_and_label(Role::TextInput, &price);
    let entered = "9007199254740993,125";
    input.set_text_value_accesskit(entered);
    harness.run();
    let input = harness.get_by_role_and_label(Role::TextInput, &price);
    assert!(input.is_focused());
    assert_eq!(input.accesskit_node().value().as_deref(), Some(entered));
    assert!(input.accesskit_node().data().invalid().is_none());
    assert!(input.accesskit_node().data().error_message().is_none());
    assert!(harness.query_by_label(&issue).is_none());
    assert!(
        harness
            .query_by_label(catalogue.text("manual.invalid"))
            .is_none()
    );
    let viewport = harness.ctx.input(|input| input.content_rect());
    assert_eq!(viewport.size(), egui::vec2(400.0, 320.0));
    assert!(viewport.contains_rect(input.rect()));
    assert!(crate::input_frame_paint::visible(&harness, input.rect()));
    let (clip, painted) =
        crate::control_paint::text_bounds(&harness, entered).ok_or("Missing painted price")?;
    assert!(clip.contains_rect(painted));
    assert!(
        harness
            .state_mut()
            .shell
            .manual_mut()
            .take_command()
            .is_none()
    );

    harness.key_press(Key::Tab);
    harness.run();
    let Some(ManualCommand::Edit {
        id: edited, edits, ..
    }) = harness.state_mut().shell.manual_mut().take_command()
    else {
        return Err("Expected a price edit on leaving the field".into());
    };
    assert_eq!(edited, id);
    assert_eq!(
        edits,
        [ManualEdit::Price(
            row,
            Some("9007199254740993.125".parse()?)
        )]
    );
    Ok(())
}
