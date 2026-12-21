// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comparing two admitted images without replacing either reading.

#[path = "group.rs"]
mod group;

#[path = "section_continuation.rs"]
mod section_continuation;

#[path = "size_comparison.rs"]
mod sizes;

#[path = "terminal_choices.rs"]
mod terminals;

use super::super::{at_time, versions};
use super::recovery::{self, activate};
use crate::Fixture;
use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tallyline_capture::api::model::{
    CaptureTime, CaptureTimeSettings, FileArrival, FolderEvidence, LocalResolution,
};
use tallyline_game::api::model::GameEnvironment;
use tallyline_reference_data::api::model::{Endpoint, EndpointData};
use tallyline_shared_kernel::api::model::{ContainerSize, Timestamp};
use tallyline_ui::api::model::{BackgroundEvent, ShopCheck};
use tallyline_workflows::api::model::Theme;

const PIN: &str = "Keep shop for comparison";
const CLEAR: &str = "Clear comparison";
const OLD: &str = "Image 1 · Price (aUEC/SCU) · 9,200";
const CURRENT: &str = "Image 2 · Price (aUEC/SCU) · 9,300";

fn pair(screen: egui::Vec2) -> Result<Harness<'static, Fixture>, String> {
    pair_with(screen, super::commodity_list())
}

fn catalogue_event(
    goods: EndpointData,
    failed: Option<Endpoint>,
) -> Result<BackgroundEvent, String> {
    crate::age::reference_update(
        vec![EndpointData::Terminals(vec![recovery::orbituary()]), goods],
        failed,
    )
}

fn pair_with(screen: egui::Vec2, goods: EndpointData) -> Result<Harness<'static, Fixture>, String> {
    let mut harness = crate::configured_shell(screen, Theme::HighContrast, 2.)?;
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    shell.receive(versions(5));
    shell.receive(versions(50));
    for n in 1..=2 {
        let instant = Timestamp::from_seconds(10 * u64::from(n));
        let time = CaptureTime::from_resolution(
            Some(LocalResolution::Unique(instant)),
            instant,
            FileArrival::Imported,
            CaptureTimeSettings::default(),
        );
        let live = FolderEvidence {
            from_path: Some(GameEnvironment::Live),
            ..FolderEvidence::default()
        };
        shell.receive(at_time(n, live, time));
    }
    shell.receive(catalogue_event(goods, None)?);
    harness.run();
    Ok(harness)
}

fn read(harness: &mut Harness<'_, Fixture>, price: &str) -> Result<(), String> {
    read_with_sizes(harness, price, None)
}

fn request_shop(harness: &mut Harness<'_, Fixture>) -> Result<ShopCheck, String> {
    activate(harness, "Check location locally");
    let shell = &mut harness.state_mut().shell;
    let location = shell.take_location_check().ok_or("location")?;
    shell.receive(BackgroundEvent::LocationChecked {
        ticket: location.ticket(),
        hints: location.read(|_| Some("Orbituary".into())),
    });
    harness.run();
    activate(harness, super::PREVIEW);
    harness
        .state_mut()
        .shell
        .take_shop_check()
        .ok_or("shop".into())
}

fn read_with_sizes(
    harness: &mut Harness<'_, Fixture>,
    price: &str,
    sizes: Option<&[ContainerSize]>,
) -> Result<(), String> {
    read_unselected(harness, price, sizes)?;
    activate(harness, "Orbituary · UEX ID 3");
    Ok(())
}

fn assess(harness: &mut Harness<'_, Fixture>) -> Result<(), String> {
    let shell = &mut harness.state_mut().shell;
    let check = shell.take_shop_terminal_check().ok_or("terminal check")?;
    assert!(shell.take_shop_terminal_check().is_none());
    shell.receive(check.assess(Timestamp::from_seconds(120)));
    harness.run();
    Ok(())
}

fn read_unselected(
    harness: &mut Harness<'_, Fixture>,
    price: &str,
    sizes: Option<&[ContainerSize]>,
) -> Result<(), String> {
    super::correct(harness)?;
    let shop = request_shop(harness)?;
    let ticket = shop.ticket();
    let preview = shop
        .read(&mut recovery::CorrectedShop(price))
        .ok_or("shop rows")?;
    let rows = if let Some(sizes) = sizes {
        let mut rows = preview.into_local_rows();
        rows.first_mut().ok_or("missing card")?.sizes.value = Some(sizes.to_vec());
        rows.into()
    } else {
        preview
    };
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket,
            rows: Some(rows),
        });
    harness.run();
    assess(harness)
}

const OTHER: &str = "Image 1 · Row 1 · Price (aUEC/SCU) · 9,200";

#[test]
fn reimport_drops_the_comparison_for_the_same_capture() -> Result<(), String> {
    let mut harness = pair(egui::vec2(800., 640.))?;
    read(&mut harness, "¤9,200/SCU")?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Close and clear previews");
    harness.get_by_label(CLEAR);
    activate(&mut harness, recovery::REIMPORT);
    assert!(harness.query_by_label(CLEAR).is_none());
    Ok(())
}

#[test]
fn separate_identities_keep_their_own_price_and_source_at_high_zoom() -> Result<(), String> {
    use super::names::{FIRST, SECOND, UNDECIDED, catalogue};

    let mut harness = pair_with(egui::vec2(800., 640.), catalogue())?;
    read(&mut harness, "¤9,200/SCU")?;
    harness.get_by_label(UNDECIDED).focus();
    harness.run();
    activate(&mut harness, FIRST);
    harness.get_by_label("Price (aUEC/SCU) · 9,200").focus();
    harness.run();
    let first = recovery::detail_texture(&harness)
        .map_err(|error| format!("kept at first read {error}"))?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    harness.get_by_label(UNDECIDED).focus();
    harness.run();
    activate(&mut harness, SECOND);
    harness.get_by_label("Price (aUEC/SCU) · 9,300").focus();
    harness.run();
    assert_ne!(
        first,
        recovery::detail_texture(&harness)
            .map_err(|error| format!("current after choice {error}"))?
    );
    harness.get_by_role_and_label(Role::Button, OTHER).focus();
    harness.run();
    let shown = recovery::detail_texture(&harness).map_err(|error| {
        let field = harness.get_by_label(OTHER).rect();
        let back = harness.get_by_label("Back to field").rect();
        let overview = harness.get_by_label("Shop with highlighted field").rect();
        format!("field {field:?} back {back:?} overview {overview:?} {error}")
    })?;
    assert_eq!(first, shown);
    let field = harness.get_by_label(OTHER).rect();
    let detail = harness.get_by_label("Field detail").rect();
    assert!(
        field.top() >= 0. && detail.bottom() <= 320.,
        "{field:?} {detail:?}"
    );
    assert!(harness.query_by_label(OLD).is_none());
    assert!(
        harness
            .query_by_label("The readings differ. Neither value is confirmed.")
            .is_none()
    );
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(harness.get_by_label("Back to field").is_focused());
    harness.key_press(egui::Key::Space);
    harness.run();
    assert!(harness.get_by_label(OTHER).is_focused());
    activate(&mut harness, CLEAR);
    assert!(harness.query_by_label(OTHER).is_none());
    assert!(harness.query_by_label("Field detail").is_none());
    assert!(harness.get_by_label(PIN).is_focused());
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
fn choices_compare_by_identity_and_stay_on_the_current_image() -> Result<(), String> {
    use super::names::{FIRST, SECOND, UNDECIDED, catalogue};

    let mut harness = pair_with(egui::vec2(1600., 2400.), catalogue())?;
    read(&mut harness, "¤9,200/SCU")?;
    harness.get_by_label(UNDECIDED).focus();
    harness.run();
    activate(&mut harness, FIRST);
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    harness.get_by_label(UNDECIDED).focus();
    harness.run();
    let uncertain = "Check the spelling of an uncertain commodity name.";
    harness.get_by_label(uncertain);
    activate(&mut harness, SECOND);
    assert!(harness.query_by_label(uncertain).is_none());
    activate(&mut harness, "Clear choice");
    harness.get_by_label(uncertain);
    activate(&mut harness, SECOND);
    let price = "Price (aUEC/SCU) · 9,300";
    harness.get_by_label(price).focus();
    harness.run();
    assert!(harness.query_by_label(OLD).is_none());
    harness
        .get_by_label("Commodity · Agricium · UEX ID 84")
        .focus();
    harness.run();
    activate(&mut harness, FIRST);
    let source = "Image 1 · Commodity · Agricium · UEX ID 42";
    activate(&mut harness, source);
    assert!(harness.get_by_label(source).is_focused());
    assert!(harness.query_by_label("Clear choice").is_none());
    activate(&mut harness, "Image 2 · Commodity · Agricium · UEX ID 42");
    harness.get_by_label("Clear choice");
    harness.get_by_label(price).focus();
    harness.run();
    harness.get_by_label(OLD);
    harness.get_by_label(CURRENT);
    assert!(harness.state().commands.is_empty());
    Ok(())
}

#[test]
fn comparing_prices_uses_the_selected_shop_texture_without_changing_the_report()
-> Result<(), String> {
    let mut harness = pair(egui::vec2(1600., 2400.))?;
    read(&mut harness, "¤9,200/SCU")?;
    let price = "Price (aUEC/SCU) · 9,200";
    harness.get_by_label(price).focus();
    harness.run();
    let first = recovery::detail_texture(&harness)?;
    activate(&mut harness, PIN);
    harness.get_by_label(CLEAR);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    let price = "Price (aUEC/SCU) · 9,300";
    harness.get_by_label(price).focus();
    harness.run();
    harness.get_by_label("The readings differ. Neither value is confirmed.");
    let second = recovery::detail_texture(&harness)?;
    assert_ne!(first, second);
    activate(&mut harness, OLD);
    assert_eq!(first, recovery::detail_texture(&harness)?);
    activate(&mut harness, CURRENT);
    assert_eq!(second, recovery::detail_texture(&harness)?);
    activate(&mut harness, CLEAR);
    assert!(harness.query_by_label(OLD).is_none());
    assert!(
        harness
            .get_by_role_and_label(Role::Button, PIN)
            .is_focused()
    );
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
fn at_high_zoom_price_focus_keeps_the_detail_in_view() -> Result<(), String> {
    let mut harness = pair(egui::vec2(800., 640.))?;
    read(&mut harness, "¤9,200/SCU")?;
    let price = "Price (aUEC/SCU) · 9,200";
    harness.get_by_label(price).focus();
    harness.run();
    let field = harness.get_by_label(price).rect();
    let detail = harness.get_by_label("Field detail").rect();
    assert!(
        field.top() >= 0. && detail.bottom() <= 320.,
        "{field:?} {detail:?}"
    );
    let first = recovery::detail_texture(&harness)?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    harness.get_by_label("Price (aUEC/SCU) · 9,300").focus();
    harness.run();
    activate(&mut harness, OLD);
    let shown = harness.get_by_label("Field detail").rect();
    let selected = harness.get_by_label(OLD).rect();
    assert!(
        selected.top() >= 0. && selected.bottom() <= 320. && shown.bottom() <= 320.,
        "{selected:?} {shown:?}"
    );
    assert_eq!(first, recovery::detail_texture(&harness)?);
    Ok(())
}

#[test]
fn rechecking_an_image_discards_its_kept_shop_and_reference_refresh_clears_the_pair()
-> Result<(), String> {
    let mut harness = pair(egui::vec2(1600., 2400.))?;
    read(&mut harness, "¤9,200/SCU")?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Check location locally");
    assert!(harness.query_by_label(CLEAR).is_none());
    let shell = &mut harness.state_mut().shell;
    let location = shell.take_location_check().ok_or("recheck")?;
    shell.receive(BackgroundEvent::LocationChecked {
        ticket: location.ticket(),
        hints: location.read(|_| Some("Orbituary".into())),
    });
    harness.run();
    assess(&mut harness)?;
    activate(&mut harness, "Orbituary · UEX ID 3");
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    harness.get_by_label(CLEAR);
    harness.state_mut().shell.receive(super::commodities()?);
    harness.run();
    assert!(harness.query_by_label(CLEAR).is_none());
    Ok(())
}

#[test]
fn no_region_on_the_kept_image_never_points_to_the_current_shop() -> Result<(), String> {
    let mut harness = pair(egui::vec2(1600., 2400.))?;
    read(&mut harness, "")?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    harness.get_by_label("Price (aUEC/SCU) · 9,300").focus();
    harness.run();
    activate(&mut harness, "Image 1 · Price (aUEC/SCU) · Uncertain");
    harness.get_by_label("This field has no image region in the kept shop.");
    assert!(harness.query_by_label("Field detail").is_none());
    assert!(
        harness
            .query_by_label_contains("Check the shop image below")
            .is_none()
    );
    Ok(())
}

#[test]
fn language_change_keeps_the_selected_capture_and_localises_both_labels() -> Result<(), String> {
    use tallyline_workflows::api::model::{AppSettings, UiLanguage};

    let mut harness = pair(egui::vec2(1600., 2400.))?;
    read(&mut harness, "¤9,200/SCU")?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    harness.get_by_label("Price (aUEC/SCU) · 9,300").focus();
    harness.run();
    activate(&mut harness, OLD);
    let kept = recovery::detail_texture(&harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let de = tallyline_ui::api::Catalogue::german().unwrap();
    let queue = include_str!("../../../../languages/de-DE/queue.ftl");
    for (number, price) in [("1", "9.200"), ("2", "9.300")] {
        let image = crate::translation::german(queue, "queue-capture_title", &[("number", number)])
            .unwrap();
        let field =
            crate::translation::german(queue, "queue-shop_price", &[("value", price)]).unwrap();
        let label = crate::translation::german(
            queue,
            "queue-shop_source",
            &[("image", &image), ("field", &field)],
        )
        .unwrap();
        let source = harness.get_by_role_and_label(Role::Button, &label);
        assert_eq!(source.is_focused(), number == "1");
    }
    harness.get_by_label(de.text("queue.shop_difference"));
    harness.get_by_label(de.text("queue.shop_clear"));
    assert_eq!(
        kept,
        recovery::texture(&harness, de.text("queue.shop_detail"))?
    );
    Ok(())
}

fn repeated_row(unresolved: bool) -> Result<Harness<'static, Fixture>, String> {
    let mut harness = pair(egui::vec2(1600., 2400.))?;
    read(&mut harness, "¤9,200/SCU")?;
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    append_card(&mut harness, "¤9,300/SCU", unresolved)?;
    Ok(harness)
}

fn append_card(
    harness: &mut Harness<'_, Fixture>,
    price: &str,
    unresolved: bool,
) -> Result<(), String> {
    activate(harness, super::PREVIEW);
    let shell = &mut harness.state_mut().shell;
    let request = shell.take_shop_check().ok_or("shop request")?;
    let ticket = request.ticket();
    let mut rows = request
        .read(&mut recovery::CorrectedShop(price))
        .ok_or("shop result")?
        .into_local_rows();
    let mut repeat = rows.first().ok_or("first card")?.clone();
    repeat.price.value = Ok("9400".parse().map_err(|_| "price")?);
    if unresolved {
        repeat.commodity.value = super::NameDecision::Ambiguous(vec![super::CommodityId(42)]);
    }
    rows.push(repeat);
    shell.receive(BackgroundEvent::ShopChecked {
        ticket,
        rows: Some(rows.into()),
    });
    harness.run();
    assess(harness)?;
    activate(harness, "Orbituary · UEX ID 3");
    Ok(())
}

#[test]
fn a_kept_row_preserves_its_original_position_and_has_no_edit_controls_in_either_language()
-> Result<(), String> {
    use tallyline_workflows::api::model::{AppSettings, Theme, UiLanguage};

    let mut harness = pair(egui::vec2(800., 640.))?;
    read(&mut harness, "¤9,200/SCU")?;
    append_card(&mut harness, "¤9,200/SCU", true)?;
    harness.get_by_label(super::names::UNDECIDED).focus();
    harness.run();
    activate(&mut harness, "Exclude from comparison");
    activate(&mut harness, PIN);
    activate(&mut harness, "Next image");
    read(&mut harness, "¤9,300/SCU")?;
    harness.get_by_label("Kept rows without a unique match. Both previews may be incomplete.");
    assert!(harness.query_by_label(OTHER).is_none());
    let name = "Image 1 · Row 2 · Commodity · Excluded from comparison";
    harness.get_by_label(name).focus();
    harness.run();
    assert!(harness.query_by_label("Clear choice").is_none());
    assert!(harness.query_by_label(super::names::FIRST).is_none());
    let label = "Image 1 · Row 2 · Price (aUEC/SCU) · 9,400";
    harness.get_by_label(label).focus();
    harness.run();
    let kept = recovery::detail_texture(&harness)?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    let de = tallyline_ui::api::Catalogue::german().unwrap();
    let queue = include_str!("../../../../languages/de-DE/queue.ftl");
    let image =
        crate::translation::german(queue, "queue-capture_title", &[("number", "1")]).unwrap();
    let price =
        crate::translation::german(queue, "queue-shop_price", &[("value", "9.400")]).unwrap();
    let label = crate::translation::german(
        queue,
        "queue-shop_unpaired",
        &[("image", &image), ("row", "2"), ("field", &price)],
    )
    .unwrap();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, &label)
            .is_focused()
    );
    harness.get_by_label(de.text("queue.shop_other_rows"));
    assert_eq!(
        kept,
        recovery::texture(&harness, de.text("queue.shop_detail"))?
    );
    Ok(())
}

#[test]
fn one_possible_duplicate_requires_exclusion_or_a_distinct_match() -> Result<(), String> {
    let mut harness = repeated_row(true)?;
    let ambiguous = "Check the spelling of an uncertain commodity name.";
    harness.get_by_label(ambiguous);
    let price = "Price (aUEC/SCU) · 9,300";
    harness.get_by_label(price).focus();
    harness.run();
    assert!(harness.query_by_label(OLD).is_none());
    harness.get_by_label(super::names::UNDECIDED).focus();
    harness.run();
    harness.get_by_label(super::names::FIRST);
    activate(&mut harness, "Exclude from comparison");
    assert!(harness.query_by_label(ambiguous).is_none());
    harness.get_by_label(price).focus();
    harness.run();
    harness.get_by_label(OLD);
    Ok(())
}

#[test]
fn duplicated_commodity_cannot_borrow_a_region_from_the_other_image() -> Result<(), String> {
    let mut harness = repeated_row(false)?;
    harness.get_by_label("Multiple cards on one page · Agricium (42)");
    harness.get_by_label("Price (aUEC/SCU) · 9,400").focus();
    harness.run();
    harness.get_by_label("No unique match for this commodity in both images.");
    assert!(harness.query_by_label(OLD).is_none());
    assert!(harness.query_by_label(CURRENT).is_none());
    harness.get_by_label(CLEAR);
    Ok(())
}
