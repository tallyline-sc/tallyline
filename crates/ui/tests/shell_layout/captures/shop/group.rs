// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Grouping of the two checked shop images.

#[path = "deviations.rs"]
mod deviations;

#[path = "save.rs"]
mod save;
#[path = "single.rs"]
mod single;

#[path = "worksheet.rs"]
mod worksheet;

use super::{PIN, activate, pair, read};
use crate::Fixture;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_shared_kernel::api::model::Timestamp;
use tallyline_ui::api::model::BackgroundEvent;

const PREVIEW: &str = "Preview combined readings";
const HEADING: &str = "Screenshot review";

fn request(harness: &mut Harness<'_, Fixture>) -> Result<BackgroundEvent, String> {
    activate(harness, PREVIEW);
    let shell = &mut harness.state_mut().shell;
    let check = shell.take_shop_group_check().ok_or("group request")?;
    assert!(shell.take_shop_group_check().is_none());
    Ok(check.assess(Timestamp::from_seconds(120)))
}

fn comparison() -> Result<Harness<'static, Fixture>, String> {
    let mut harness = pair(egui::vec2(800., 640.))?;
    read(&mut harness, "¤9,200/SCU")?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    Ok(harness)
}

#[test]
fn preview_keeps_both_prices_and_never_issues_a_report_command() -> Result<(), String> {
    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(HEADING);
    for page in [1, 2] {
        harness.get_by_label(&format!("Page {page} · Image {page}"));
        harness.get_by_label(&format!("Page {page} · Card 1 · Agricium (42)"));
    }
    harness.get_by_label("Price · 9,200 aUEC/SCU");
    harness.get_by_label("Price · 9,300 aUEC/SCU");
    activate(&mut harness, "Clear terminal choice");
    assert!(harness.query_by_label(HEADING).is_none());
    activate(&mut harness, "Orbituary · UEX ID 3");
    assert!(harness.query_by_label(HEADING).is_none());
    assert!(
        harness
            .state_mut()
            .shell
            .manual_mut()
            .take_command()
            .is_none()
    );
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn choosing_an_identity_replaces_a_refusal_and_reopening_it_discards_the_preview()
-> Result<(), String> {
    use super::super::names::{FIRST, UNDECIDED, catalogue};
    let mut harness = super::pair_with(egui::vec2(800., 640.), catalogue())?;
    read(&mut harness, "¤9,200/SCU")?;
    harness.get_by_label(UNDECIDED).focus();
    harness.run();
    activate(&mut harness, FIRST);
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label_contains("Cannot combine these images.");
    assert!(harness.query_by_label(HEADING).is_none());
    harness.get_by_label(UNDECIDED).focus();
    harness.run();
    activate(&mut harness, FIRST);
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(HEADING);
    harness
        .get_by_label("Commodity · Agricium · UEX ID 42")
        .focus();
    harness.run();
    activate(&mut harness, "Clear choice");
    assert!(harness.query_by_label(HEADING).is_none());
    Ok(())
}

#[test]
fn the_preview_waits_for_the_local_worker_before_accepting_another_action() -> Result<(), String> {
    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.run();
    for label in [
        PREVIEW,
        super::super::PREVIEW,
        "Check location locally",
        super::super::AREAS,
    ] {
        assert!(
            harness.get_by_label(label).accesskit_node().is_disabled(),
            "{label}"
        );
    }
    assert!(harness.get_by_label(PREVIEW).is_focused());
    harness.key_press(egui::Key::Space);
    harness.run();
    assert!(harness.state_mut().shell.take_shop_group_check().is_none());
    harness.state_mut().shell.receive(result);
    harness.run();
    assert!(harness.get_by_label("Hide combined readings").is_focused());
    assert!(
        !harness
            .get_by_label(super::super::PREVIEW)
            .accesskit_node()
            .is_disabled()
    );
    Ok(())
}

#[test]
fn the_open_preview_relabels_images_and_prices_without_requesting_another_reading()
-> Result<(), String> {
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(HEADING);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let queue = include_str!("../../../../languages/de-DE/queue.ftl");
    let review = include_str!("../../../../languages/de-DE/review.ftl");
    for (number, value) in [("1", "9.200"), ("2", "9.300")] {
        let image = crate::translation::german(
            queue,
            "queue-group_image",
            &[("first", number), ("second", number)],
        )
        .unwrap();
        let price =
            crate::translation::german(review, "review-card_price", &[("value", value)]).unwrap();
        harness.get_by_label(&image);
        harness.get_by_label(&price);
    }
    assert!(harness.query_by_label(HEADING).is_none());
    assert!(harness.state_mut().shell.take_shop_group_check().is_none());
    Ok(())
}

#[test]
fn old_preview_cannot_replace_a_new_request_for_the_same_pair() -> Result<(), String> {
    let mut harness = comparison()?;
    let old = request(&mut harness)?;
    activate(&mut harness, "Clear terminal choice");
    activate(&mut harness, "Orbituary · UEX ID 3");
    let new = request(&mut harness)?;
    harness.state_mut().shell.receive(old);
    harness.run();
    assert!(harness.query_by_label(HEADING).is_none());
    harness.state_mut().shell.receive(new);
    harness.run();
    harness.get_by_label(HEADING);
    activate(&mut harness, "Hide combined readings");
    assert!(harness.query_by_label(HEADING).is_none());
    assert!(harness.get_by_label(PREVIEW).is_focused());
    Ok(())
}
