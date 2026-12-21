// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keyboard focus and recognition markings on a working amount.

use super::{PRICE, Result, SECOND, STOCK, activate, check, reviewing};
use egui_kittest::kittest::{NodeT, Queryable};

#[test]
fn the_reading_reason_stays_separate_from_the_reference_and_the_focus_ring() -> Result<()> {
    let mut harness = reviewing()?;
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    harness.get_by_label(PRICE).focus();
    harness.run();
    let reason = "Recognition confidence not assessed. Check the original.";
    for (label, deviation) in [(PRICE, "Major deviation"), (STOCK, "Within tolerance")] {
        let field = harness.get_by_label(label);
        let description = field
            .accesskit_node()
            .data()
            .description()
            .ok_or("missing evidence")?;
        assert!(description.contains(reason), "{description}");
        assert!(description.contains(deviation), "{description}");
        assert!(description.contains("Page 1 · Card 3"), "{description}");
    }
    crate::control_paint::assert_focused_visible(&harness, &harness.get_by_label(PRICE), PRICE)?;
    assert!(
        crate::symbol_paint::find(harness.output(), tallyline_egui::symbols::EYE_QUESTION)
            .is_some()
    );
    activate(&mut harness, "Next commodity");
    let entered = harness.get_by_label(SECOND);
    let text = entered
        .accesskit_node()
        .data()
        .description()
        .ok_or("typed field")?;
    assert!(text.contains("Entered manually") && !text.contains(reason));
    let missing = harness.get_by_label("Stock · No value selected");
    assert_eq!(
        missing.accesskit_node().data().description(),
        Some("Correction required. No working value selected. · Commodity · UEX ID 43")
    );
    missing.focus();
    harness.run();
    assert!(crate::symbol_paint::find(harness.output(), tallyline_egui::symbols::EDIT).is_some());
    assert!(harness.state_mut().shell.take_ocr_decision().is_none());
    Ok(())
}

#[test]
fn confidence_fits_between_the_focus_ring_and_the_painted_text() -> Result<()> {
    let mut harness = reviewing()?;
    let result = check(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    for label in [PRICE, STOCK] {
        harness.get_by_label(label).focus();
        harness.run();
        let field = harness.get_by_label(label).rect();
        let (_, text) = crate::control_paint::text_bounds(&harness, label).ok_or("field text")?;
        let palette = tallyline_egui::Theme::HighContrast.palette();
        let stroke = |token| {
            let colour = palette.color(token).expect("design token");
            harness.output().shapes.iter().find_map(|paint| {
                let egui::Shape::Rect(shape) = &paint.shape else {
                    return None;
                };
                (shape.stroke.color == colour
                    && shape.stroke.width == 2.0
                    && shape.rect.contains(field.center()))
                .then_some(shape.rect)
            })
        };
        let ring = stroke("focus-ring").ok_or("keyboard outline")?;
        let cue = stroke("confidence-confirm-border").ok_or("confidence outline")?;
        assert!(ring.shrink(2.0).contains_rect(cue), "{ring:?} {cue:?}");
        assert!(cue.shrink(2.0).contains_rect(text), "{cue:?} {text:?}");
    }
    Ok(())
}
