// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard access to local manual screenshots without starting an upload.

use std::error::Error;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_game::api::model::GameEnvironment;
use tallyline_reporting::api::AttachmentEdit;
use tallyline_reporting::api::model::{
    AttachmentBinding, AttachmentRegion, AttachmentTime, ImageHash, Report, ReportId, ReportKey,
};
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp, TradeSide};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, View};
use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage, UiScale};

type Outcome = Result<(), Box<dyn Error>>;

fn draft(id: u64) -> Result<Report, Box<dyn Error>> {
    channel_draft(id, GameEnvironment::Live)
}

fn channel_draft(id: u64, channel: GameEnvironment) -> Result<Report, Box<dyn Error>> {
    let key = ReportKey::new(TerminalId(11), TradeSide::Buy, channel)?;
    let mut report = Report::manual(
        ReportId(id),
        key,
        Timestamp::from_seconds(100),
        Some("4.10.2"),
    )?;
    report.add_commodity(CommodityId(42))?;
    Ok(report)
}

fn attach(report: &mut Report) -> Result<AttachmentBinding, Box<dyn Error>> {
    let binding =
        AttachmentBinding::new(ImageHash::new([1; 32]), AttachmentRegion::new(0, 10, 4, 2)?);
    report.edit_attachment(AttachmentEdit::Select(
        binding,
        AttachmentTime::ImportedFile(Timestamp::from_seconds(90)),
    ))?;
    Ok(binding)
}

#[test]
fn the_screenshot_list_skips_plain_drafts_and_opens_only_the_chosen_report() -> Outcome {
    for language in [UiLanguage::English, UiLanguage::German] {
        let theme = Theme::HighContrast;
        let mut harness = super::configured_shell(egui::vec2(800.0, 640.0), theme, 1.0)?;
        let shell = &mut harness.state_mut().shell;
        shell.receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(theme, true)
                .with_ui_language(language)
                .with_ui_scale(UiScale::Percent200),
        ));
        let mut first = draft(1)?;
        let mut other = draft(2)?;
        let binding = attach(&mut first)?;
        attach(&mut other)?;
        first.edit_attachment(AttachmentEdit::ConfirmPreview(binding))?;
        first.edit_attachment(AttachmentEdit::BindWorkingCopy(
            binding,
            ImageHash::new([2; 32]),
        ))?;
        shell.receive(BackgroundEvent::ReportsLoaded {
            reports: vec![draft(3)?, first, other],
            selected: None,
        });
        shell.leave_settings();
        harness.run();
        let catalogue = Catalogue::english()?.for_language(language);
        let list = harness.get_by_role_and_label(Role::Region, catalogue.text("home.screenshots"));
        list.get_by_role_and_label(Role::Label, catalogue.text("home.check_time"));
        list.get_by_role_and_label(Role::Label, catalogue.text("home.check_region"));
        let action = |id| {
            if language == UiLanguage::German {
                format!("Entwurf {id} fortsetzen · LIVE · Kauf · UEX-ID 11")
            } else {
                format!("Resume Draft {id} · LIVE · Buy · UEX ID 11")
            }
        };
        assert!(
            list.query_by_role_and_label(Role::Button, &action(3))
                .is_none()
        );
        list.get_by_role_and_label(Role::Button, &action(1));
        let target = action(2);
        list.get_by_role_and_label(Role::Button, &target).focus();
        harness.run();
        let button = harness.get_by_role_and_label(Role::Button, &target);
        crate::control_paint::assert_focused_visible(&harness, &button, &target)?;
        harness.key_press(egui::Key::Space);
        harness.run();
        let state = &mut harness.state_mut().shell;
        assert_eq!(state.view(), View::Manual);
        assert_eq!(state.manual().selected().map(Report::id), Some(ReportId(2)));
        assert!(state.manual().attachment_preview().is_none());
        assert!(state.manual_mut().take_command().is_none());
        assert!(state.take_submission_command().is_none());
        assert!(harness.state().commands.is_empty());
    }
    Ok(())
}

#[test]
fn returning_to_a_screenshot_draft_preserves_invalid_text_and_does_not_switch_reports() -> Outcome {
    let mut harness = super::shell(egui::vec2(1100.0, 800.0))?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::Light, true),
    ));
    shell.receive(super::age::reference_event()?);
    let mut first = draft(1)?;
    let mut other = draft(2)?;
    attach(&mut first)?;
    attach(&mut other)?;
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![first, other],
        selected: Some(ReportId(1)),
    });
    shell.show_manual();
    harness.run();
    let price = "Price per SCU for commodity 42 (aUEC/SCU)";
    let field = harness.get_by_role_and_label(Role::TextInput, price);
    field.focus();
    harness.run();
    harness
        .get_by_role_and_label(Role::TextInput, price)
        .set_text_value_accesskit("1.2.3");
    harness.run();
    harness.state_mut().shell.leave_settings();
    harness.run();
    let list = harness.get_by_role_and_label(Role::Region, "Drafts with screenshots");
    assert!(
        list.query_by_role_and_label(Role::Button, "Resume Draft 2 · LIVE · Buy · UEX ID 11")
            .is_none()
    );
    list.get_by_role_and_label(Role::Button, "Resume Draft 1 · LIVE · Buy · UEX ID 11")
        .focus();
    harness.run();
    harness.key_press(egui::Key::Space);
    harness.run();
    assert_eq!(harness.state().shell.view(), View::Manual);
    let field = harness.get_by_role_and_label(Role::TextInput, price);
    assert_eq!(field.accesskit_node().value().as_deref(), Some("1.2.3"));
    assert!(
        harness
            .state_mut()
            .shell
            .manual_mut()
            .take_command()
            .is_none()
    );
    Ok(())
}

#[test]
fn a_mixed_channel_list_retains_focus_and_updates_the_description_after_confirmation() -> Outcome {
    let mut harness = super::shell(egui::vec2(800.0, 640.0))?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::Light, true),
    ));
    let mut second = channel_draft(2, GameEnvironment::Ptu)?;
    let binding = attach(&mut second)?;
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![draft(1)?, second.clone()],
        selected: None,
    });
    shell.leave_settings();
    harness.run();
    let action = "Resume Draft 2 · PTU · Buy · UEX ID 11";
    let button = harness.get_by_role_and_label(Role::Button, action);
    assert_eq!(
        button.accesskit_node().data().description(),
        Some("Review and save the screenshot region")
    );
    button.focus();
    harness.run();
    second.edit_attachment(AttachmentEdit::ConfirmPreview(binding))?;
    second.edit_attachment(AttachmentEdit::BindWorkingCopy(
        binding,
        ImageHash::new([2; 32]),
    ))?;
    second.edit_attachment(AttachmentEdit::ConfirmTime(Timestamp::from_seconds(90)))?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ReportsLoaded {
            reports: vec![second],
            selected: None,
        });
    harness.run();
    let button = harness.get_by_role_and_label(Role::Button, action);
    assert_eq!(
        button.accesskit_node().data().description(),
        Some("Region and time confirmed")
    );
    crate::control_paint::assert_focused_visible(&harness, &button, action)?;
    harness.key_press(egui::Key::Space);
    harness.run();
    assert_eq!(
        harness.state().shell.manual().selected().map(Report::id),
        Some(ReportId(2))
    );
    Ok(())
}

#[test]
fn the_workspace_limits_the_preview_and_keeps_all_drafts_in_the_editor() -> Outcome {
    let mut harness = super::shell(egui::vec2(1100.0, 800.0))?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::Light, true),
    ));
    let mut reports = Vec::new();
    for id in 1..=6 {
        let mut report = draft(id)?;
        attach(&mut report)?;
        reports.push(report);
    }
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports,
        selected: None,
    });
    shell.leave_settings();
    harness.run();
    let list = harness.get_by_role_and_label(Role::Region, "Drafts with screenshots");
    list.get_by_role_and_label(Role::Button, "Resume Draft 5 · LIVE · Buy · UEX ID 11");
    let last = "Resume Draft 6 · LIVE · Buy · UEX ID 11";
    assert!(list.query_by_role_and_label(Role::Button, last).is_none());
    list.get_by_label("More drafts are available in manual entry.");
    list.get_by_role_and_label(Role::Button, "Open manual entry")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, last);
    assert!(harness.state().shell.manual().selected().is_none());
    Ok(())
}

#[test]
fn a_deliberately_chosen_channel_is_preserved_when_another_draft_arrives() -> Outcome {
    let mut harness = super::shell(egui::vec2(1100.0, 800.0))?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::Light, true),
    ));
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: Vec::new(),
        selected: None,
    });
    shell.show_manual();
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioButton, "PTU")
        .click();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    shell.leave_settings();
    let mut report = draft(1)?;
    attach(&mut report)?;
    shell.receive(BackgroundEvent::ReportsLoaded {
        reports: vec![report],
        selected: None,
    });
    harness.run();
    let list = harness.get_by_role_and_label(Role::Region, "Drafts with screenshots");
    list.get_by_role_and_label(Role::Label, "Draft 1 · LIVE · Buy · UEX ID 11");
    assert!(
        list.query_by_role_and_label(Role::Button, "Resume Draft 1 · LIVE · Buy · UEX ID 11")
            .is_none()
    );
    list.get_by_role_and_label(Role::Button, "Open manual entry")
        .click();
    harness.run();
    assert!(harness.state().shell.manual().selected().is_none());
    assert_eq!(
        harness
            .get_by_role_and_label(Role::RadioButton, "PTU")
            .accesskit_node()
            .data()
            .toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    Ok(())
}
