// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Conflicting shop observations never choose or confirm a value on focus.

use super::{PREVIEW, commodities, corrected, recovery};
use egui::{Key, Role};
use egui_kittest::kittest::Queryable;
use tallyline_shared_kernel::api::model::ImageRaster;
use tallyline_ui::api::model::BackgroundEvent;
use tallyline_workflows::api::ShopDetector;
use tallyline_workflows::api::model::{LayoutRefusal, ShopLines};

struct TwoPrices;

impl ShopDetector for TwoPrices {
    fn read_shop(
        &mut self,
        _: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        lines.observe(
            "IN STOCK x",
            [[20., 46.], [110., 46.], [110., 60.], [20., 60.]],
        )?;
        for (price, y) in [("¤9,200/SCU", 134.), ("¤9,250/SCU", 150.)] {
            lines.observe(
                price,
                [[425., y], [515., y], [515., y + 11.], [425., y + 11.]],
            )?;
        }
        Ok(())
    }
}

#[test]
fn checking_a_competing_source_requires_an_explicit_choice_and_preserves_uncertainty()
-> Result<(), String> {
    let mut harness = corrected()?;
    harness.state_mut().shell.receive(commodities()?);
    harness.run();
    recovery::activate(&mut harness, PREVIEW);
    let shop = harness.state_mut().shell.take_shop_check().unwrap();
    let ticket = shop.ticket();
    let rows = shop.read(&mut TwoPrices).ok_or("no preview")?;
    assert_eq!(rows.local_rows().len(), 1);
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::ShopChecked {
            ticket,
            rows: Some(rows),
        });
    harness.run();
    let price = "Price (aUEC/SCU) · Uncertain";
    for _ in 0..2 {
        harness.key_press(Key::Tab);
        harness.run();
    }
    assert!(harness.get_by_label(price).is_focused());
    harness.get_by_label("Multiple readings");
    harness.key_press(Key::Space);
    harness.run();
    let back = "Back to field";
    assert!(harness.get_by_label(back).is_focused());
    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.get_by_label("View area 1 of 2").is_focused());
    let second = "View area 2 of 2";
    harness.key_press(Key::Tab);
    harness.run();
    assert!(harness.get_by_label(second).is_focused());
    assert!(harness.query_by_label("Field detail").is_none());
    harness.key_press(Key::Space);
    harness.run();
    harness.get_by_role_and_label(Role::Image, "Field detail");
    recovery::activate(&mut harness, back);
    assert!(harness.get_by_label(price).is_focused());
    harness.key_press(Key::Tab);
    harness.run();
    harness.get_by_label("No reading");
    assert!(harness.query_by_label("Field detail").is_none());
    assert!(harness.query_by_label(second).is_none());
    harness.get_by_label(price).focus();
    harness.run();
    assert!(harness.query_by_label("Field detail").is_none());
    assert!(harness.state().commands.is_empty());
    Ok(())
}
