// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Offline navigation, asset and interaction contracts.

use tallyline_egui::symbols;

#[test]
fn the_specimen_is_local_and_complete() -> super::Result<()> {
    let html = super::render()?;
    for external in ["<script", "http:", "https:", "type=\"submit\""] {
        assert!(!html.contains(external), "{external}");
    }
    assert!(html.contains("<form method=\"dialog\">"));
    assert_eq!(html.matches("<section ").count(), 8);
    assert_eq!(html.matches("<article class=\"entry\">").count(), 196);
    assert_eq!(html.matches("<div class=\"colour\">").count(), 99);
    assert_eq!(html.matches("<code class=\"hex ").count(), 297);
    assert_eq!(html.matches("<div class=\"specimen\">").count(), 20);
    assert!(html.contains("Tabler Outline 3.57.0"));
    assert!(!html.contains("MaterialSymbolsRounded"));
    assert!(html.contains("width-icon:1.5px"));
    for &(name, symbol) in symbols::ALL {
        let paths = symbol.svg_paths().ok_or("Missing paths")?;
        assert!(html.matches(paths).count() >= 3, "{name}");
        assert!(html.contains(&format!("<code>{name}</code>")), "{name}");
    }
    for value in html.split("href=\"#").skip(1) {
        let (id, _) = value.split_once('"').ok_or("Malformed link")?;
        assert!(html.contains(&format!("<section id=\"{id}\"")), "{id}");
    }
    Ok(())
}

#[test]
fn a_reading_problem_is_separate_from_a_comparison() -> super::Result<()> {
    let html = super::render()?;
    let (_, row) = html
        .split_once("id=\"pick-correct\"")
        .ok_or("Missing row")?;
    let (row, _) = row.split_once("</label>").ok_or("Unclosed row")?;
    assert!(row.contains("Correct</span><span>—</span>"));
    assert!(html.contains("Δ +26.2%"));
    assert!(html.contains("Channel LIVE"));
    for catalogue in [
        tallyline_ui::api::Catalogue::english()?,
        tallyline_ui::api::Catalogue::german()?,
    ] {
        assert!(html.contains(&super::escape(catalogue.text("onboarding.introduction"))));
    }
    assert!(html.contains("id=\"lang-de\""));
    for scale in tallyline_workflows::api::model::UiScale::ALL {
        let percent = scale.percent();
        assert!(html.contains(&format!("id=\"size-{percent}\"")));
        assert!(html.contains(&format!("--sample-size:{percent}%")));
    }
    Ok(())
}
