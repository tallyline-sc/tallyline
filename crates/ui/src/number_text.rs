// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Localised decimal presentation without binary arithmetic.

use crate::api::Catalogue;
use egui::{Response, Ui};
use std::fmt::Display;
use std::str::FromStr;
use tallyline_egui::{NumericField, NumericUnit};
use tallyline_shared_kernel::api::model::{ContainerSize, Delta, PricePerScu, ScuQuantity};

pub(crate) fn container_sizes(sizes: impl Iterator<Item = ContainerSize>) -> String {
    sizes
        .map(|size| size.scu().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// An ungrouped decimal whose separator stays bound to an unfinished edit.
pub(crate) struct DecimalInput {
    text: String,
    separator: &'static str,
    edited: bool,
}

impl DecimalInput {
    pub(crate) fn new(value: Option<impl Display>) -> Self {
        Self {
            text: value.map(|value| value.to_string()).unwrap_or_default(),
            separator: ".",
            edited: false,
        }
    }

    fn prepare(&mut self, catalogue: &Catalogue) {
        let separator = if catalogue.is_german() { "," } else { "." };
        if self.separator != separator && (!self.edited || self.text.is_empty()) {
            if let Some(position) = self.text.find(self.separator) {
                self.text.replace_range(position..=position, separator);
            }
            self.separator = separator;
        }
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        id_salt: &str,
        label: &str,
        unit: NumericUnit,
    ) -> Response {
        self.prepare(catalogue);
        let response = ui.add(NumericField {
            id_salt,
            label,
            value: &mut self.text,
            unit,
        });
        self.edited |= response.changed();
        response
    }

    pub(crate) fn parsed<T: FromStr>(&self) -> Result<Option<T>, ()> {
        let text = self.text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        let foreign = if self.separator == "," { '.' } else { ',' };
        if text.contains(foreign)
            || text
                .split_once(self.separator)
                .is_some_and(|(_, fraction)| {
                    fraction.is_empty() || fraction.contains(self.separator)
                })
        {
            return Err(());
        }
        if self.separator == "," && text.contains(',') {
            text.replace(',', ".").parse().map(Some).map_err(|_| ())
        } else {
            text.parse().map(Some).map_err(|_| ())
        }
    }

    pub(crate) fn matches<T: FromStr + PartialEq>(&self, stored: Option<T>) -> bool {
        self.parsed() == Ok(stored)
    }

    pub(crate) fn retain_pending<T: FromStr + PartialEq>(
        &mut self,
        previous: &mut Self,
        stored: Option<T>,
    ) {
        if previous.edited && !previous.matches(stored) {
            std::mem::swap(self, previous);
        }
    }
}

pub(crate) fn price(value: PricePerScu, catalogue: &Catalogue) -> String {
    grouped(&value.to_string(), catalogue)
}

pub(crate) fn quantity(value: ScuQuantity, catalogue: &Catalogue) -> String {
    grouped(&value.to_string(), catalogue)
}

pub(crate) fn difference(value: Delta, catalogue: &Catalogue) -> String {
    let text = grouped(&value.to_string(), catalogue);
    if value.is_zero() || text.starts_with('\u{2212}') {
        text
    } else {
        format!("+{text}")
    }
}

pub(crate) fn percentage(value: &str, catalogue: &Catalogue) -> String {
    let mut text = grouped(value, catalogue);
    if catalogue.is_german() {
        text.push('\u{a0}');
    }
    text.push('%');
    text
}

pub(crate) fn grouped(value: &str, catalogue: &Catalogue) -> String {
    let (thousands, decimal) = if catalogue.is_german() {
        ('.', ',')
    } else {
        (',', '.')
    };
    let (sign, digits) = if let Some(digits) = value.strip_prefix('-') {
        ("\u{2212}", digits)
    } else if let Some(digits) = value.strip_prefix('+') {
        ("+", digits)
    } else {
        ("", value)
    };
    let (integer, fraction) = digits
        .split_once('.')
        .map_or((digits, None), |(integer, fraction)| {
            (integer, Some(fraction))
        });
    let mut text = String::from(sign);
    for (index, digit) in integer.chars().enumerate() {
        if index != 0 && (integer.len() - index).is_multiple_of(3) {
            text.push(thousands);
        }
        text.push(digit);
    }
    if let Some(fraction) = fraction {
        text.push(decimal);
        text.push_str(fraction);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{Catalogue, DecimalInput, PricePerScu, ScuQuantity};

    #[test]
    fn saved_decimals_follow_the_display_language_but_pending_edits_keep_their_separator() {
        let german = Catalogue::german().expect("German messages");
        let english = Catalogue::english().expect("English messages");
        let stored: PricePerScu = "1234.125".parse().expect("stored price");
        let mut input = DecimalInput::new(Some(stored));
        input.prepare(&german);
        assert_eq!(input.text, "1234,125");
        assert!(input.matches(Some(stored)));
        input.prepare(&english);
        assert_eq!(input.text, "1234.125");
        for (writing, next, raw) in [(&german, &english, "1,234"), (&english, &german, "1.234")] {
            let mut input = DecimalInput::new(None::<PricePerScu>);
            input.prepare(writing);
            input.text = raw.to_owned();
            input.edited = true;
            input.prepare(next);
            let expected: PricePerScu = "1.234".parse().expect("fractional price");
            assert_eq!(input.text, raw);
            assert!(input.matches(Some(expected)));
            let mut unrelated = DecimalInput::new(None::<PricePerScu>);
            unrelated.retain_pending(&mut input, None::<PricePerScu>);
            unrelated.prepare(next);
            assert_eq!(unrelated.text, raw);
            assert!(unrelated.matches(Some(expected)));
            let mut saved = DecimalInput::new(Some(expected));
            saved.retain_pending(&mut unrelated, Some(expected));
            saved.prepare(next);
            assert_ne!(saved.text, raw);
            assert!(saved.matches(Some(expected)));
        }
    }

    #[test]
    fn a_rejected_stock_value_stays_invalid_until_the_field_is_cleared() {
        let german = Catalogue::german().expect("German messages");
        let english = Catalogue::english().expect("English messages");
        let stored = Some(ScuQuantity::whole(1));
        let mut input = DecimalInput::new(stored);
        input.prepare(&german);
        input.text = "1.234".to_owned();
        input.edited = true;
        assert!(input.parsed::<ScuQuantity>().is_err());
        let mut restored = DecimalInput::new(stored);
        restored.retain_pending(&mut input, stored);
        restored.prepare(&english);
        assert_eq!(restored.text, "1.234");
        assert!(restored.parsed::<ScuQuantity>().is_err());
        restored.text.clear();
        restored.prepare(&english);
        restored.text.push_str("1.234");
        assert!(restored.matches(Some("1.234".parse::<ScuQuantity>().expect("stock"))));
    }

    #[test]
    fn decimal_editors_reject_grouping_and_mixed_or_incomplete_amounts() {
        let german = Catalogue::german().expect("German messages");
        let english = Catalogue::english().expect("English messages");
        for (catalogue, wrong) in [(&german, "12.5"), (&english, "12,5")] {
            let mut input = DecimalInput::new(None::<ScuQuantity>);
            input.prepare(catalogue);
            for value in [
                wrong, "1.234,56", "1,234.56", "1 234", "1,2,3", "1.2.3", "1,", "1.",
            ] {
                input.text = value.to_owned();
                assert!(input.parsed::<ScuQuantity>().is_err(), "{value}");
            }
            input.text.clear();
            assert!(input.matches(None::<ScuQuantity>));
        }
    }

    #[test]
    fn locale_changes_punctuation_without_rounding_or_reinterpreting_the_amount() {
        let english = Catalogue::english().expect("English messages");
        let german = Catalogue::german().expect("German messages");
        let price: PricePerScu = "9007199254740993.00001".parse().expect("exact price");
        let quantity: ScuQuantity = "1234567.89".parse().expect("exact quantity");
        assert_eq!(super::price(price, &english), "9,007,199,254,740,993.00001");
        assert_eq!(super::price(price, &german), "9.007.199.254.740.993,00001");
        assert_eq!(super::quantity(quantity, &english), "1,234,567.89");
        assert_eq!(super::quantity(quantity, &german), "1.234.567,89");
        assert_eq!(price.to_string(), "9007199254740993.00001");
        assert_eq!(quantity.to_string(), "1234567.89");
    }

    #[test]
    fn price_and_stock_display_do_not_confuse_fractions_and_thousands() {
        let german = Catalogue::german().expect("German messages");
        let english = Catalogue::english().expect("English messages");
        for (raw, de, en) in [
            ("1.234", "1,234", "1.234"),
            ("1234", "1.234", "1,234"),
            ("0", "0", "0"),
            (
                "0.0000000000000000000000000001",
                "0,0000000000000000000000000001",
                "0.0000000000000000000000000001",
            ),
        ] {
            let price = raw.parse::<PricePerScu>().expect("exact price");
            let stock = raw.parse::<ScuQuantity>().expect("exact quantity");
            for (catalogue, expected) in [(&german, de), (&english, en)] {
                assert_eq!(super::price(price, catalogue), expected);
                assert_eq!(super::quantity(stock, catalogue), expected);
            }
            assert_eq!(price.to_string(), raw);
            assert_eq!(stock.to_string(), raw);
        }
    }

    #[test]
    fn review_changes_preserve_direction_zero_and_percentage_precision() {
        let german = Catalogue::german().expect("German messages");
        let english = Catalogue::english().expect("English messages");
        let low = ScuQuantity::whole(1);
        let high: ScuQuantity = "1235.5".parse().expect("exact stock");
        let gain = high.difference(low).expect("positive difference");
        let loss = low.difference(high).expect("negative difference");
        let equal = low.difference(low).expect("unchanged stock");
        assert_eq!(super::difference(gain, &english), "+1,234.5");
        assert_eq!(super::difference(gain, &german), "+1.234,5");
        assert_eq!(super::difference(loss, &german), "\u{2212}1.234,5");
        assert_eq!(super::difference(equal, &german), "0");
        assert_eq!(super::percentage("-12.50", &english), "\u{2212}12.50%");
        assert_eq!(super::percentage("+12.50", &german), "+12,50\u{a0}%");
    }
}
