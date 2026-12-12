// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sample observations for comparing independent reading and deviation cues.

use std::fmt::Write as _;
use tallyline_egui::symbols;

struct Sample {
    id: &'static str,
    commodity: &'static str,
    price: &'static str,
    reference: &'static str,
    age: &'static str,
    change: &'static str,
    difference: &'static str,
    glyph: symbols::Symbol,
    status: &'static str,
    action: &'static str,
}

const EXAMPLES: [Sample; 5] = [
    Sample {
        id: "equal",
        commodity: "Agricultural Supplies",
        price: "1,124",
        reference: "1,124",
        age: "1 day ago",
        change: "Equal",
        difference: "0",
        glyph: symbols::EQUAL,
        status: "Matches UEX",
        action: "The reading matches the previous price. No price decision is needed.",
    },
    Sample {
        id: "minor",
        commodity: "Carbon",
        price: "2,368",
        reference: "2,340",
        age: "2 days ago",
        change: "Δ +1.2%",
        difference: "+28",
        glyph: symbols::ARROWS_RIGHT_LEFT,
        status: "Minor deviation",
        action: "Cross-check the price. This small change alone does not block release.",
    },
    Sample {
        id: "major",
        commodity: "Carbon-Silk",
        price: "1,315",
        reference: "1,042",
        age: "3 days ago",
        change: "Δ +26.2%",
        difference: "+273",
        glyph: symbols::ALERT_OCTAGON,
        status: "Major deviation",
        action: "The reading is clear, but the price is outside tolerance. Check it against the terminal before confirming.",
    },
    Sample {
        id: "missing",
        commodity: "Diamond",
        price: "3,128",
        reference: "None",
        age: "No terminal price",
        change: "No reference",
        difference: "—",
        glyph: symbols::DATABASE_QUESTION,
        status: "No reference",
        action: "No previous price at this terminal. Compare with the commodity average of 3,120 aUEC. It is a separate reference.",
    },
    Sample {
        id: "correct",
        commodity: "Astatine",
        price: "—",
        reference: "2,750",
        age: "5 hours ago",
        change: "Correct",
        difference: "—",
        glyph: symbols::EDIT,
        status: "Unreadable price",
        action: "Enter the price shown at the terminal. The previous UEX price is a reference only.",
    },
];

pub(super) fn show(html: &mut String, css: &mut String) -> super::Result<()> {
    let mut rows = String::new();
    let mut details = String::new();
    for sample in EXAMPLES {
        let Sample {
            id,
            commodity,
            price,
            reference,
            age,
            change,
            difference,
            glyph,
            status,
            action,
        } = sample;
        let checked = if id == "major" { "checked" } else { "" };
        let confirmation = if id == "major" {
            r#"<label class="confirm"><input type="checkbox" id="confirm">Confirm 1,315 in this example</label>
            <p class="accepted" role="status">Confirmed for this price only. The deviation remains visible.</p>"#
        } else {
            ""
        };
        let glyph = super::sized_icon(glyph, 16);
        let cells = match id {
            "correct" => format!(r#"<span class="change">{glyph}{change}</span><span>—</span>"#),
            "equal" => format!(r#"<b>{price}</b><span class="change">{change}</span>"#),
            _ => format!(r#"<b>{price}</b><span class="change">{glyph}{change}</span>"#),
        };
        write!(
            rows,
            r#"<label class="row {id}"><input type="radio" name="sample" id="pick-{id}" aria-label="{commodity}, {price} aUEC per SCU, {status}, {change}" {checked}>
            <strong>{commodity}</strong>{cells}</label>"#
        )?;
        write!(
            css,
            ".demo:has(#pick-{id}:checked) .detail.{id}{{display:block}}"
        )?;
        write!(
            details,
            r#"<div class="detail {id}"><div class="flag">{glyph}{status}</div>
            <h3>{commodity}</h3>
            <dl><div><dt>Price / SCU</dt><dd>{price}</dd></div><div><dt>UEX price</dt><dd>{reference}</dd></div><div><dt>Difference</dt><dd>{difference}</dd></div></dl>
            <small>{age} · aUEC per SCU</small><p>{action}</p>{confirmation}</div>"#
        )?;
    }
    write!(
        html,
        r##"<section id="overview" tabindex="-1">
    <h1>Report review</h1>
    <p class="intro">Select a commodity to see what changed and what to do next.</p>
    <div class="demo">
      <div class="context"><h2>Area 18 <span>· Sell</span></h2>
      <span class="tag test">{science}Test</span><span class="muted">Channel LIVE</span>
      <label class="compact"><input type="checkbox" id="compact">Compact rows</label></div>
      <div class="review">
        <fieldset class="rows"><legend class="sr">Select a commodity</legend>
        <div class="row headings" aria-hidden="true"><span>Commodity</span><span>Price / SCU</span><span>Comparison</span></div>
        {rows}
        <div class="hint">{key} Use arrow keys to change rows</div>
        </fieldset>
        <div class="details" aria-live="polite">{details}</div>
      </div>
    </div>
    <div class="note">Sample data · No connection to UEX. Changes stay on this page.</div>
    <h2 class="below">Foundations</h2>
    <div class="previews">
      <a href="#colour"><div class="swatches"><span></span><span></span><span></span><span></span><span></span></div>Colour <span>→</span></a>
      <a href="#type"><div class="letters">Aa <b>1,315</b></div>Typography <span>→</span></a>
      <a href="#icons"><div class="samples">{samples}</div>Icons <span>→</span></a>
    </div></section>"##,
        science = super::sized_icon(symbols::FLASK, 16),
        key = super::icon(symbols::KEYBOARD),
        samples = [
            symbols::SCAN,
            symbols::FILE_PENCIL,
            symbols::CIRCLE_CHECK,
            symbols::CLOUD_CHECK
        ]
        .map(super::icon)
        .join("")
    )?;
    Ok(())
}
