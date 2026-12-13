// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Literal vocabulary for terminal location.

/// A recognised terminal label, with no free text or field interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorLabel {
    /// Terminal header, for location only.
    Commodities,
    /// Shop title.
    ShopInventory,
    /// Location selector title.
    YourInventories,
    /// Cargo size row caption.
    AvailableCargoSize,
}

impl AnchorLabel {
    pub(crate) const fn inventory(self) -> bool {
        matches!(self, Self::ShopInventory | Self::YourInventories)
    }

    pub(crate) fn recognise(text: &str) -> Option<Self> {
        if !text
            .bytes()
            .all(|byte| byte.is_ascii_alphabetic() || matches!(byte, b' ' | b'(' | b')'))
        {
            return None;
        }
        let matches = |expected: &str| {
            let mut observed = text.split_ascii_whitespace();
            expected.split(' ').all(|word| {
                observed
                    .next()
                    .is_some_and(|s| s.eq_ignore_ascii_case(word))
            }) && observed.next().is_none()
        };
        if matches("COMMODITIES") {
            Some(Self::Commodities)
        } else if matches("SHOP INVENTORY") {
            Some(Self::ShopInventory)
        } else if matches("YOUR INVENTORIES") {
            Some(Self::YourInventories)
        } else if matches("AVAILABLE CARGO SIZE") || matches("AVAILABLE CARGO SIZE (SCU)") {
            Some(Self::AvailableCargoSize)
        } else {
            None
        }
    }
}
