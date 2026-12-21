// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source-bound capture inspection in the desktop queue.

#[path = "recovery/shop_paint.rs"]
pub(super) mod shop_paint;
pub(crate) use shop_paint::texture;
pub(super) use shop_paint::{detail_texture, edge_raster, raster, raster_with_scroll};

use super::{admission, capture_id, versions};
use crate::Fixture;
use egui::{Key, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_capture::api::model::FolderEvidence;
use tallyline_game::api::model::GameEnvironment;
use tallyline_ui::api::model::{
    BackgroundEvent, CaptureInspection, CaptureReview, CaptureReviewFailure,
};
use tallyline_workflows::api::model::{
    AppSettings, LocateMiss, PanelProposal, ProfileMiss, Theme, UiLanguage,
};

pub(super) fn queue() -> Result<Harness<'static, Fixture>, String> {
    let mut harness = crate::configured_shell(egui::vec2(800., 640.), Theme::HighContrast, 2.)?;
    let shell = &mut harness.state_mut().shell;
    shell.show_submission_queue();
    shell.receive(versions(20));
    for n in 1..=2 {
        shell.receive(admission(
            n,
            FolderEvidence {
                from_path: Some(GameEnvironment::Live),
                ..FolderEvidence::default()
            },
        ));
    }
    harness.run();
    Ok(harness)
}

pub(super) const LOCATE: &str = "Find terminal panels locally";

pub(super) const REIMPORT: &str = "Re-import image";

pub(super) fn activate(harness: &mut Harness<'_, Fixture>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
}

#[test]
fn a_late_result_for_another_image_cannot_replace_the_current_review() -> Result<(), String> {
    let mut harness = queue()?;
    activate(&mut harness, LOCATE);
    let first = harness.state_mut().shell.take_capture_inspection().unwrap();
    activate(&mut harness, "Next image");
    activate(&mut harness, LOCATE);
    let second = harness.state_mut().shell.take_capture_inspection().unwrap();
    assert_eq!(second.id, capture_id(2));
    assert_ne!(first.ticket, second.ticket);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: first.ticket,
            result: Err(CaptureReviewFailure::Reader),
        });
    harness.run();
    assert!(harness.query_by_label("Crop manually").is_none());
    assert!(harness.get_by_label(LOCATE).accesskit_node().is_disabled());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: second.ticket,
            result: Err(CaptureReviewFailure::Source),
        });
    harness.run();
    harness.get_by_label_contains("Cannot read the original");
    assert!(harness.query_by_label("Crop manually").is_none());
    activate(&mut harness, REIMPORT);
    let retry = harness.state_mut().shell.take_capture_inspection().unwrap();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: retry.ticket,
            result: Err(CaptureReviewFailure::Reader),
        });
    harness.run();
    harness.get_by_label_contains("Local recognition is unavailable");
    activate(&mut harness, "Crop manually");
    assert!(
        harness
            .get_by_role_and_label(
                Role::TextInput,
                tallyline_ui::api::Catalogue::english()
                    .unwrap()
                    .text("attachment.header_bottom")
            )
            .is_focused()
    );
    Ok(())
}

#[test]
fn reimport_reuses_the_image_and_replaces_the_old_search() -> Result<(), String> {
    let mut harness = queue()?;
    activate(&mut harness, LOCATE);
    let first = harness.state_mut().shell.take_capture_inspection().unwrap();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: first.ticket,
            result: Err(CaptureReviewFailure::Reader),
        });
    harness.run();
    harness.get_by_label("Crop manually");
    assert!(harness.get_by_label(REIMPORT).is_focused());
    harness.key_press(Key::Enter);
    harness.run();
    let next = harness.state_mut().shell.take_capture_inspection().unwrap();
    assert_eq!(next.id, first.id);
    assert_ne!(next.ticket, first.ticket);
    assert!(matches!(next.operation, CaptureInspection::Locate));
    assert!(
        harness
            .get_by_label(REIMPORT)
            .accesskit_node()
            .is_disabled()
    );
    assert!(harness.query_by_label("Crop manually").is_none());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: first.ticket,
            result: Err(CaptureReviewFailure::Source),
        });
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Cannot read the original")
            .is_none()
    );
    harness.key_press(Key::Space);
    harness.run();
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_inspection()
            .is_none()
    );
    let de = tallyline_ui::api::Catalogue::german().map_err(|error| error.to_string())?;
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::SettingsLoaded(
        AppSettings::from_persisted(Theme::HighContrast, false)
            .with_ui_language(UiLanguage::German),
    ));
    shell.receive(BackgroundEvent::CaptureReviewed {
        ticket: next.ticket,
        result: Err(CaptureReviewFailure::NotReady),
    });
    harness.run();
    let action = harness.get_by_role_and_label(Role::Button, de.text("queue.capture_reimport"));
    let reason = harness.get_by_label(de.text("queue.capture_not_ready"));
    assert!(action.accesskit_node().is_disabled());
    assert!(
        action
            .accesskit_node()
            .data()
            .described_by()
            .contains(&reason.accesskit_node().locate().0)
    );
    Ok(())
}

#[test]
fn suggested_corners_need_a_header_and_return_focus_to_their_own_action() -> Result<(), String> {
    use tallyline_workflows::api::model::EstimatedPanels;

    let mut harness = queue()?;
    let catalogue = tallyline_ui::api::Catalogue::german().unwrap();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::SettingsLoaded(
            AppSettings::from_persisted(Theme::HighContrast, false)
                .with_ui_language(UiLanguage::German),
        ));
    harness.run();
    activate(&mut harness, catalogue.text("queue.capture_locate"));
    let request = harness.state_mut().shell.take_capture_inspection().unwrap();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: request.ticket,
            result: Ok(CaptureReview::Located(PanelProposal::Estimated {
                shop: [[160, 10], [710, 10], [710, 310], [160, 310]],
                location: [[2, 10], [150, 10], [150, 60], [2, 60]],
                estimated: EstimatedPanels::Both,
            })),
        });
    harness.run();
    harness.get_by_label(catalogue.text("queue.capture_estimate_both"));
    let open = catalogue.text("queue.capture_review_corners");
    activate(&mut harness, open);
    assert!(
        harness
            .get_by_label(catalogue.text("attachment.header_bottom"))
            .is_focused()
    );
    for (field, value) in &crate::terminal_panels::FIELDS[2..] {
        let input = harness.get_by_role_and_label(
            Role::TextInput,
            catalogue.text(&format!("attachment.{field}")),
        );
        assert_eq!(input.value().as_deref(), Some(*value), "{field}");
    }
    assert!(
        harness
            .get_by_label(catalogue.text("attachment.inspect_panels"))
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_inspection()
            .is_none()
    );
    activate(&mut harness, catalogue.text("attachment.close_panels"));
    let action = harness.get_by_label(open);
    assert!(action.is_focused());
    assert!(action.rect().top() >= 0. && action.rect().bottom() <= 320.);
    Ok(())
}

#[test]
fn a_missed_terminal_keeps_the_current_image_and_offers_manual_recovery() -> Result<(), String> {
    let mut harness = queue()?;
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_inspection()
            .is_none()
    );
    harness.get_by_role_and_label(Role::Button, LOCATE).focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let request = harness.state_mut().shell.take_capture_inspection().unwrap();
    assert_eq!(request.id, capture_id(1));
    assert!(matches!(request.operation, CaptureInspection::Locate));
    assert!(harness.get_by_label(LOCATE).accesskit_node().is_disabled());
    assert!(harness.get_by_label(LOCATE).is_focused());
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: request.ticket,
            result: Ok(CaptureReview::Located(PanelProposal::Missing(
                ProfileMiss::Unmatched(LocateMiss::WrongScreen),
            ))),
        });
    harness.run();
    harness.get_by_label_contains("too small or too far away");
    harness.get_by_role_and_label(Role::Button, "Crop manually");
    assert!(harness.get_by_label(REIMPORT).is_focused());
    assert!(
        harness
            .state_mut()
            .shell
            .take_capture_inspection()
            .is_none()
    );
    harness.get_by_label("Ready for recognition · LIVE · UEX LIVE");
    Ok(())
}

struct SingleHeading;

impl tallyline_workflows::api::TextDetector for SingleHeading {
    fn read_tile(
        &mut self,
        _: &tallyline_shared_kernel::api::model::ImageRaster,
        lines: &mut tallyline_workflows::api::model::AnchorLines<'_>,
    ) -> Result<(), tallyline_workflows::api::model::AnchorReadError> {
        lines.observe(
            "SHOP INVENTORY",
            [[200., 24.], [340., 24.], [340., 44.], [200., 44.]],
            None,
        )
    }
}

pub(super) fn orbituary() -> tallyline_reference_data::api::model::Terminal {
    use tallyline_reference_data::api::model::{Terminal, TerminalText};
    use tallyline_shared_kernel::api::model::TerminalId;

    Terminal::new(
        TerminalId(3),
        TerminalText {
            name: "Cargo office".into(),
            nickname: "Desk".into(),
            display_name: "Orbituary".into(),
            location: "Orbituary".into(),
        },
        true,
    )
}

pub(super) struct CorrectedShop<'a>(pub(super) &'a str);

impl tallyline_workflows::api::ShopDetector for CorrectedShop<'_> {
    fn read_shop(
        &mut self,
        shop: &tallyline_shared_kernel::api::model::ImageRaster,
        lines: &mut tallyline_workflows::api::model::ShopLines<'_>,
    ) -> Result<(), tallyline_workflows::api::model::LayoutRefusal> {
        lines.observe(
            "IN STOCK x",
            [[20., 46.], [110., 46.], [110., 60.], [20., 60.]],
        )?;
        self.read_card(shop, lines)
    }
}

impl CorrectedShop<'_> {
    pub(super) fn read_card(
        &self,
        shop: &tallyline_shared_kernel::api::model::ImageRaster,
        lines: &mut tallyline_workflows::api::model::ShopLines<'_>,
    ) -> Result<(), tallyline_workflows::api::model::LayoutRefusal> {
        assert_eq!([shop.width(), shop.height()], [550, 300]);
        assert!(!shop.argb().contains(&0xffff_00ff));
        for (text, x, y) in [("Agricium", 110., 97.), ("0 SCU", 450., 97.)] {
            lines.observe(
                text,
                [[x, y], [x + 90., y], [x + 90., y + 14.], [x, y + 14.]],
            )?;
        }
        if !self.0.is_empty() {
            lines.observe(self.0, shop_paint::PRICE)?;
        }
        Ok(())
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ui_6_q_integration__resume_both_readings_after_failed_localisation() -> Result<(), String> {
    use tallyline_reference_data::api::model::EndpointData;
    use tallyline_shared_kernel::api::model::TerminalId;
    use tallyline_workflows::api::model::LocationHints;

    let mut harness = queue()?;
    let catalogue = tallyline_ui::api::Catalogue::english().unwrap();
    harness
        .state_mut()
        .shell
        .receive(crate::age::cached_references(vec![
            EndpointData::Terminals(vec![orbituary()]),
            super::shop::commodity_list(),
        ])?);
    harness.run();
    activate(&mut harness, LOCATE);
    let locate = harness.state_mut().shell.take_capture_inspection().unwrap();
    let raster = shop_paint::raster()?;
    let proposal =
        tallyline_workflows::api::locate_for_review(&raster, &mut SingleHeading).unwrap();
    assert_eq!(
        proposal,
        PanelProposal::Missing(ProfileMiss::Unmatched(LocateMiss::NotLocated))
    );
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: locate.ticket,
            result: Ok(CaptureReview::Located(proposal)),
        });
    harness.run();
    activate(&mut harness, "Crop manually");
    assert!(
        harness
            .query_by_label(catalogue.text("attachment.panel_file"))
            .is_none()
    );
    for (field, value) in &crate::terminal_panels::FIELDS[1..] {
        let input = harness.get_by_role_and_label(
            Role::TextInput,
            catalogue.text(&format!("attachment.{field}")),
        );
        assert!(input.is_focused(), "{field} lost focus");
        assert!(input.rect().bottom() <= 320., "{field} below the window");
        harness
            .input_mut()
            .events
            .push(egui::Event::Text((*value).to_owned()));
        harness.run();
        harness.key_press(Key::Tab);
        harness.run();
    }
    assert!(harness.get_by_label("Preview both areas").is_focused());
    harness.key_press(Key::Space);
    harness.run();
    let failed = harness.state_mut().shell.take_capture_inspection().unwrap();
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: failed.ticket,
            result: Err(CaptureReviewFailure::Changed),
        });
    harness.run();
    harness.get_by_label_contains("The original file has changed");
    assert!(harness.query_by_label("Check location locally").is_none());
    harness.get_by_label("Preview both areas").focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    let request = harness.state_mut().shell.take_capture_inspection().unwrap();
    assert_eq!(request.id, locate.id);
    assert_ne!(request.ticket, failed.ticket);
    assert_ne!(request.ticket, locate.ticket);
    let CaptureInspection::Correct(selection) = request.operation else {
        return Err("The search must not restart".into());
    };
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::CaptureReviewed {
            ticket: request.ticket,
            result: Ok(CaptureReview::Corrected(Box::new(
                selection.preview(&raster).unwrap(),
            ))),
        });
    harness.run();
    assert!(harness.state_mut().shell.take_location_check().is_none());
    activate(&mut harness, "Check location locally");
    let check = harness.state_mut().shell.take_location_check().unwrap();
    let ticket = check.ticket();
    let hints = check.read(|image| {
        assert_eq!([image.width(), image.height()], [148, 50]);
        assert!(image.argb().iter().all(|pixel| *pixel == 0xff12_3456));
        Some("Orbituary".into())
    });
    assert!(matches!(&hints, LocationHints::Candidates(ids) if ids == &[TerminalId(3)]));
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::LocationChecked { ticket, hints });
    harness.run();
    harness.get_by_label_contains("Orbituary");
    assert!(harness.state_mut().shell.take_shop_check().is_none());
    activate(&mut harness, "Read shop locally");
    let shop = harness.state_mut().shell.take_shop_check().unwrap();
    let ticket = shop.ticket();
    let rows = shop
        .read(&mut CorrectedShop("¤9,200/SCU"))
        .expect("one local pass");
    assert_eq!(rows.local_rows().len(), 1);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket,
            rows: Some(rows),
        });
    harness.run();
    harness.get_by_label(
        "Agricium · Price (aUEC/SCU) 9,200 · Quantity (SCU) 0 · Cargo sizes (SCU) Uncertain",
    );
    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.get_by_label("Commodity · Agricium").is_focused());
    harness.get_by_role_and_label(Role::Image, "Shop with highlighted field");
    harness.get_by_role_and_label(Role::Image, "Field detail");
    harness.key_press(Key::Enter);
    harness.run();
    let back = "Back to field";
    assert!(harness.get_by_label(back).is_focused());
    shop_paint::visible(&harness)?;
    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.get_by_label("Enlarge detail").is_focused());
    harness.key_press_modifiers(egui::Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(harness.get_by_label(back).is_focused());
    harness.key_press(Key::Space);
    harness.run();
    assert!(harness.get_by_label("Commodity · Agricium").is_focused());
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        harness
            .get_by_label("Price (aUEC/SCU) · 9,200")
            .is_focused()
    );
    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.get_by_label("Quantity (SCU) · 0").is_focused());
    shop_paint::visible(&harness)?;
    shop_paint::check(&mut harness)?;
    harness
        .state_mut()
        .shell
        .receive(crate::age::cached_event(EndpointData::Terminals(
            Vec::new(),
        ))?);
    harness.run();
    assert!(harness.query_by_label_contains("Orbituary").is_none());
    assert!(harness.query_by_label_contains("Agricium").is_none());
    assert!(
        harness
            .query_by_label(catalogue.text("attachment.location_suggestions"))
            .is_none()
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
