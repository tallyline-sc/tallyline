// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Committed field decisions shared by the review and the input descriptions.

use tallyline_reporting::api::model::{ReportRow, ReviewField};
use tallyline_shared_kernel::api::model::CommodityId;

pub(crate) struct Decision {
    pub(crate) field: ReviewField,
    pub(crate) commodity: CommodityId,
    pub(crate) approved: bool,
    pub(crate) revoked: bool,
    pub(crate) unreviewed: bool,
}

impl Decision {
    pub(crate) fn price(row: &ReportRow) -> Self {
        Self {
            field: ReviewField::Price(row.id()),
            commodity: row.commodity(),
            approved: row.price_confirmation().is_some(),
            revoked: row.price_confirmation_revoked(),
            unreviewed: row.price_unreviewed(),
        }
    }

    pub(crate) fn stock(row: &ReportRow) -> Self {
        Self {
            field: ReviewField::Stock(row.id()),
            commodity: row.commodity(),
            approved: row.stock_confirmation().is_some(),
            revoked: row.stock_confirmation_revoked(),
            unreviewed: row.stock_unreviewed(),
        }
    }

    pub(crate) fn status(row: &ReportRow) -> Self {
        Self {
            field: ReviewField::Status(row.id()),
            commodity: row.commodity(),
            approved: row.status_confirmation().is_some(),
            revoked: row.status_confirmation_revoked(),
            unreviewed: row.status_unreviewed(),
        }
    }
}
