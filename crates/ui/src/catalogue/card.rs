// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Localised sources and numeric findings for screenshot review.

use super::{Catalogue, Message};
use fluent_bundle::FluentArgs;
use tallyline_shared_kernel::api::model::CommodityId;

impl Catalogue {
    pub(crate) fn ocr_coverage(
        &self,
        compared: usize,
        missing: usize,
        inconclusive: usize,
        unset: usize,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set("compared", compared.to_string());
        args.set("missing", missing.to_string());
        args.set("inconclusive", inconclusive.to_string());
        args.set("unset", unset.to_string());
        self.format(Message::HomeOcrCoverage, &args)
    }

    pub(crate) fn working_deviations(&self, major: usize, minor: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("major", major.to_string());
        args.set("minor", minor.to_string());
        self.format(Message::ReviewWorkingDeviations, &args)
    }

    pub(crate) fn shop_candidate(&self, name: &str, id: CommodityId) -> String {
        let mut args = FluentArgs::new();
        args.set("name", name);
        args.set("id", id.0.to_string());
        self.format(Message::QueueShopCandidate, &args)
    }

    pub(crate) fn kept_shop(
        &self,
        number: usize,
        terminal: &str,
        side: Message,
        time: &str,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set("image", self.numbered(Message::QueueCaptureTitle, number));
        args.set("terminal", terminal);
        args.set("side", self.label(side));
        args.set("time", time);
        self.format(Message::QueueShopKept, &args)
    }

    pub(crate) fn shop_source(&self, number: usize, field: String) -> String {
        let mut args = FluentArgs::new();
        args.set("image", self.numbered(Message::QueueCaptureTitle, number));
        args.set("field", field);
        self.format(Message::QueueShopSource, &args)
    }

    pub(crate) fn shop_unpaired(&self, image: usize, row: usize, field: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("image", self.numbered(Message::QueueCaptureTitle, image));
        args.set("row", row.to_string());
        args.set("field", field);
        self.format(Message::QueueShopUnpaired, &args)
    }

    pub(crate) fn shop_row(&self, name: &str, price: &str, quantity: &str, sizes: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("name", name);
        args.set("price", price);
        args.set("quantity", quantity);
        args.set("sizes", sizes);
        self.format(Message::QueueShopRow, &args)
    }

    pub(crate) fn shop_field(&self, field: Message, value: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("value", value);
        self.format(field, &args)
    }

    pub(crate) fn shop_region(&self, position: usize, count: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("position", position.to_string());
        args.set("count", count.to_string());
        self.format(Message::QueueShopRegion, &args)
    }

    pub(crate) fn choice_action(
        &self,
        action: &str,
        image: usize,
        name: &str,
        field: &str,
    ) -> String {
        let mut args = FluentArgs::new();
        args.set("action", action);
        args.set("image", self.numbered(Message::QueueCaptureTitle, image));
        args.set("name", name);
        args.set("field", field);
        self.format(Message::ReviewChoiceAction, &args)
    }

    pub(crate) fn card_position(&self, page: usize, card: usize, name: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("page", page.to_string());
        args.set("card", card.to_string());
        args.set("name", name);
        self.format(Message::ReviewCardPosition, &args)
    }

    pub(crate) fn card_field(
        &self,
        literal: Message,
        finding: Message,
        reading: Result<String, Message>,
    ) -> String {
        let mut args = FluentArgs::new();
        let message = match reading {
            Ok(number) => {
                args.set("value", number);
                literal
            }
            Err(reason) => {
                args.set("reason", self.label(reason));
                finding
            }
        };
        self.format(message, &args)
    }
}
