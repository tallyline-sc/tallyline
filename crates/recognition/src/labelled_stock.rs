// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Buy-side stock evidence when a label displaces the quantity downwards.

use crate::numeric_fields::{CardNumbers, FieldMatch, NumericBox};
use crate::quantity_token::{self, QuantityLayout, QuantityToken};

type Corners = [[f64; 2]; 4];

pub(crate) struct LabelledStock {
    heading: FieldMatch<()>,
    crossing: FieldMatch<QuantityToken>,
    explicit_price: bool,
}

impl LabelledStock {
    pub(crate) fn new() -> Self {
        Self {
            heading: FieldMatch::Missing,
            crossing: FieldMatch::Missing,
            explicit_price: false,
        }
    }

    pub(crate) fn heading(&mut self, index: usize, corners: Corners) {
        self.heading.record(index, corners, ());
    }

    pub(crate) fn price(&mut self, text: &str) {
        self.explicit_price = text.ends_with("/SCU");
    }

    pub(crate) fn stock(&mut self, index: usize, line: &NumericBox<'_>) {
        self.crossing.record(
            index,
            line.corners,
            quantity_token::parse_quantity_token(line.text, line.quantity_layout),
        );
    }

    pub(crate) fn resolve(self, fields: &mut CardNumbers) {
        let FieldMatch::Single(label) = self.heading else {
            return;
        };
        let FieldMatch::Single(price) = &fields.price else {
            return;
        };
        if !self.explicit_price {
            return;
        }
        let mut admit = |stock: crate::numeric_fields::FieldCandidate<QuantityToken>| {
            if stacked(label.corners, stock.corners) && stacked(stock.corners, price.corners) {
                fields
                    .quantity
                    .record(stock.line, stock.corners, stock.reading);
            }
        };
        match self.crossing {
            FieldMatch::Missing => {}
            FieldMatch::Single(stock) => admit(stock),
            FieldMatch::Ambiguous(stocks) => stocks.into_iter().for_each(admit),
        }
    }

    pub(crate) fn eligible(line: &NumericBox<'_>) -> bool {
        line.quantity_layout == QuantityLayout::Isolated && line.text.ends_with("SCU")
    }
}

fn stacked(above: Corners, below: Corners) -> bool {
    let [a, b, c, d] = above;
    let [e, f, g, h] = below;
    c[1].max(d[1]) < e[1].min(f[1])
        && a[0].max(d[0]) < f[0].min(g[0])
        && h[0].max(e[0]) < b[0].min(c[0])
}
