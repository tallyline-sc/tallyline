// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local OCR review after a restart, independent of manual submission.

#[path = "ocr_merge.rs"]
mod merge;
#[path = "ocr_panels.rs"]
mod panels;
#[path = "ocr_split.rs"]
mod split;

use super::{at_time, capture_id};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSettings, FileArrival, FolderEvidence, LocalResolution,
};
use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_reporting::api::model::{ImageHash, ReportId, ReportKey};
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp, TradeSide};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{BackgroundEvent, View};
use tallyline_workflows::api::model::{
    AppSettings, CatalogueComparison, ManualPanels, NameUncertainty, OcrChoices, OcrDraft,
    OcrDraftError, OcrField, OcrFindings, OcrPage, OcrSource, OcrVersion, ScrollCoverage, Theme,
    UiLanguage, UiScale,
};

fn settings(language: UiLanguage) -> BackgroundEvent {
    BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::HighContrast, true)
            .with_ui_scale(UiScale::Percent200)
            .with_ui_language(language),
    )
}

fn manual() -> BackgroundEvent {
    BackgroundEvent::ReportsLoaded {
        reports: Vec::new(),
        selected: None,
    }
}

pub(super) fn page(number: u8) -> Result<OcrPage, String> {
    let instant = Timestamp::from_seconds(10);
    let BackgroundEvent::CaptureImported(image) = at_time(
        u16::from(number),
        FolderEvidence {
            from_path: Some(GameEnvironment::Live),
            ..FolderEvidence::default()
        },
        CaptureTime::from_resolution(
            Some(LocalResolution::Unique(instant)),
            instant,
            FileArrival::Imported,
            CaptureTimeSettings::default(),
        ),
    ) else {
        return Err("Expected an imported capture".into());
    };
    let geometry = ManualPanels::new(
        [[160, 10], [710, 10], [710, 310], [160, 310]],
        [[2, 10], [150, 10], [150, 60], [2, 60]],
        8,
    )
    .source_geometry([720, 320])
    .map_err(|error| format!("{error:?}"))?;
    Ok(OcrPage {
        image,
        version: OcrVersion::Unknown,
        digest: ImageHash::new([number; 32]),
        geometry,
        cards: Vec::new(),
    })
}

pub(super) fn saved(id: ReportId) -> Result<Box<OcrDraft>, String> {
    saved_page(id, 1)
}

pub(super) fn saved_page(id: ReportId, number: u8) -> Result<Box<OcrDraft>, String> {
    let image_page = page(number)?;
    let source = OcrSource {
        capture: image_page.image.origin().id,
        card: 2,
    };
    let choices = OcrChoices {
        sources: vec![source],
        sizes: None,
        status: None,
        price: Some(OcrField {
            value: "2700.5".parse().map_err(|error| format!("{error:?}"))?,
            source: None,
        }),
        stock: Some(OcrField {
            value: "0".parse().map_err(|error| format!("{error:?}"))?,
            source: Some(source),
        }),
    };
    Ok(Box::new(OcrDraft {
        review: Default::default(),
        id,
        key: ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live)
            .map_err(|error| format!("{error:?}"))?,
        observed_at: CaptureInstant::Certain(Timestamp::from_seconds(10)),
        created_at: Timestamp::from_seconds(100),
        pages: vec![image_page],
        findings: OcrFindings {
            scroll: ScrollCoverage::Unknown,
            full_coverage: false,
            names: NameUncertainty::default(),
            partial_only: Vec::new(),
            repeated_cards: Vec::new(),
            catalogue: CatalogueComparison::NoReference,
        },
        choices: [
            (CommodityId(42), choices),
            (
                CommodityId(43),
                OcrChoices {
                    sources: vec![source],
                    sizes: None,
                    status: None,
                    price: None,
                    stock: None,
                },
            ),
        ]
        .into(),
    }))
}

#[test]
fn the_ocr_list_survives_manual_refresh_and_opens_only_on_request() -> Result<(), String> {
    for manual_first in [true, false] {
        let mut harness =
            crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 1.0)?;
        let shell = &mut harness.state_mut().shell;
        shell.receive(settings(UiLanguage::English));
        shell.leave_settings();
        if manual_first {
            shell.receive(manual());
        }
        let id = ReportId(31);
        shell.receive(BackgroundEvent::OcrDraftsLoaded(Ok(vec![id])));
        if !manual_first {
            shell.receive(manual());
        }
        harness.run();
        assert!(harness.state_mut().shell.take_ocr_request().is_none());
        let list = harness.get_by_role_and_label(Role::Region, "Saved OCR drafts");
        let open = "Inspect OCR draft 31";
        list.get_by_role_and_label(Role::Button, open).focus();
        harness.run();
        let button = harness.get_by_role_and_label(Role::Button, open);
        crate::control_paint::assert_focused_visible(&harness, &button, open)?;
        harness.key_press(egui::Key::Enter);
        harness.run();
        let shell = &mut harness.state_mut().shell;
        let (ticket, requested) = shell.take_ocr_request().ok_or("missing local read")?;
        assert_eq!(requested, id);
        assert!(shell.take_ocr_request().is_none());
        shell.receive(BackgroundEvent::OcrOpened {
            checked: tallyline_shared_kernel::api::model::Timestamp::from_seconds(4_612),
            ticket,
            result: Ok(saved(id)?),
        });
        shell.receive(manual());
        harness.run();
        harness.get_by_label("Draft 31 · LIVE · Buy · UEX ID 11");
        harness.get_by_label("Price · 2,700.5 aUEC/SCU");
        harness.get_by_label("Entered manually");
        harness.get_by_label("Stock · 0 SCU");
        harness.get_by_label("Page 1 · Card 3");
        assert!(
            harness
                .get_by_role_and_label(Role::Button, "Re-import image")
                .accesskit_node()
                .is_disabled()
        );
        harness
            .state_mut()
            .shell
            .receive(settings(UiLanguage::German));
        harness.run();
        harness.get_by_label("Entwurf 31 · LIVE · Kauf · UEX-ID 11");
        harness.get_by_label("Preis · 2.700,5 aUEC/SCU");
        harness.get_by_label("Bestand · 0 SCU");
        harness.get_by_label("Seite 1 · Karte 3");
        let de = Catalogue::german().map_err(|error| error.to_string())?;
        let blocked =
            harness.get_by_role_and_label(Role::Button, de.text("queue.capture_reimport"));
        let reason = harness.get_by_label(de.text("queue.capture_owned"));
        assert!(blocked.accesskit_node().is_disabled());
        assert!(
            blocked
                .accesskit_node()
                .data()
                .described_by()
                .contains(&reason.accesskit_node().locate().0)
        );
        let next = de.text("home.ocr_next_row");
        harness.get_by_role_and_label(Role::Button, next).focus();
        harness.run();
        harness.key_press(egui::Key::Space);
        harness.run();
        harness.get_by_label("Ware 2 von 2");
        for field in ["review-card_price_issue", "review-card_stock_issue"] {
            let text = crate::translation::german(
                include_str!("../../../languages/de-DE/review.ftl"),
                field,
                &[("reason", de.text("home.ocr_unset"))],
            )
            .ok_or("missing German field")?;
            harness.get_by_label(&text);
        }
        assert!(harness.query_by_label("Bestand · 0 SCU").is_none());
        let back = de.text("home.ocr_previous_row");
        let previous = harness.get_by_role_and_label(Role::Button, back);
        crate::control_paint::assert_focused_visible(&harness, &previous, back)?;
        harness.key_press(egui::Key::Enter);
        harness.run();
        harness.get_by_label("Bestand · 0 SCU");
        for (amount, source) in [
            ("Preis · 2.700,5 aUEC/SCU", "Manuell eingegeben"),
            ("Bestand · 0 SCU", "Seite 1 · Karte 3"),
        ] {
            harness.key_press(egui::Key::Tab);
            harness.run();
            let field = harness.get_by_label(amount);
            crate::control_paint::assert_focused_visible(&harness, &field, amount)?;
            let (clip, text) =
                crate::control_paint::text_bounds(&harness, source).ok_or("source clipped")?;
            assert!(clip.contains_rect(text));
        }
        let shell = &mut harness.state_mut().shell;
        assert_eq!(shell.view(), View::Home);
        assert!(shell.take_ocr_request().is_none());
        assert!(shell.manual().selected().is_none());
        assert!(shell.manual_mut().take_command().is_none());
        assert!(shell.take_submission_command().is_none());
        assert!(harness.state().commands.is_empty());
    }
    Ok(())
}

#[test]
fn a_failed_ocr_list_is_distinct_from_an_empty_list() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::Light, 1.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(settings(UiLanguage::English));
    shell.leave_settings();
    shell.receive(BackgroundEvent::OcrDraftsLoaded(Ok(Vec::new())));
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Region, "Saved OCR drafts")
            .is_none()
    );
    let action = "Check reference data";
    harness.get_by_role_and_label(Role::Button, action).focus();
    harness.run();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrDraftsLoaded(Err(
            OcrDraftError::Invalid,
        )));
    harness.run();
    harness.get_by_label("The list of saved OCR drafts could not be read.");
    let button = harness.get_by_role_and_label(Role::Button, action);
    crate::control_paint::assert_focused_visible(&harness, &button, action)?;
    Ok(())
}

#[test]
fn keyboard_paging_and_stale_answers_cannot_open_another_draft() -> Result<(), String> {
    let mut harness = crate::configured_shell(egui::vec2(800.0, 640.0), Theme::HighContrast, 1.0)?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(settings(UiLanguage::German));
    shell.leave_settings();
    let ids = (1..=6).map(ReportId).collect();
    shell.receive(BackgroundEvent::OcrDraftsLoaded(Ok(ids)));
    harness.run();
    harness.get_by_label("Seite 1 von 2");
    let de = Catalogue::german().map_err(|error| error.to_string())?;
    let next = de.text("home.ocr_next");
    let back = de.text("home.ocr_previous");
    harness.get_by_role_and_label(Role::Button, next).focus();
    harness.run();
    harness.key_press(egui::Key::Space);
    harness.run();
    harness.get_by_label("Seite 2 von 2");
    let previous = harness.get_by_role_and_label(Role::Button, back);
    crate::control_paint::assert_focused_visible(&harness, &previous, back)?;
    harness
        .get_by_role_and_label(Role::Button, "OCR-Entwurf 6 ansehen")
        .focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let (first, id) = shell.take_ocr_request().ok_or("missing local read")?;
    assert_eq!(id, ReportId(6));
    shell.receive(BackgroundEvent::OcrDraftsLoaded(Ok(vec![id])));
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "OCR-Entwurf 6 ansehen")
        .focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    let (second, _) = shell.take_ocr_request().ok_or("missing local read")?;
    assert_ne!(first, second);
    shell.receive(BackgroundEvent::OcrOpened {
        checked: tallyline_shared_kernel::api::model::Timestamp::from_seconds(4_612),
        ticket: first,
        result: Ok(saved(id)?),
    });
    shell.receive(BackgroundEvent::OcrOpened {
        checked: tallyline_shared_kernel::api::model::Timestamp::from_seconds(4_612),
        ticket: second,
        result: Ok(saved(ReportId(5))?),
    });
    harness.run();
    harness.get_by_label(de.text("home.ocr_error"));
    assert!(harness.query_by_label("Bestand · 0 SCU").is_none());
    assert!(
        harness
            .state_mut()
            .shell
            .take_submission_command()
            .is_none()
    );
    Ok(())
}
