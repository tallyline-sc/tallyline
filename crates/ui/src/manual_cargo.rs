// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only container sizes for manual entries and saved OCR drafts.

use crate::api::Catalogue;
use crate::catalogue::Message;
use crate::{manual_age, manual_review_details, status_line};
use tallyline_egui::{Theme, TypeStyle, symbols};
use tallyline_reference_data::api::model::{
    EffectiveStaleness, PriorReference, PriorReferenceSource,
};
use tallyline_shared_kernel::api::model::{CommodityId, ContainerSize, Timestamp};

pub(crate) fn omitted(
    ui: &mut egui::Ui,
    commodity: CommodityId,
    reason: Message,
    catalogue: &Catalogue,
    theme: Theme,
) {
    status_line::show(
        ui,
        &catalogue.manual_commodity(reason, commodity),
        symbols::SEND_OFF,
        "neutral-fg",
        theme,
    );
}

pub(crate) fn reference(
    ui: &mut egui::Ui,
    commodity: CommodityId,
    reference: Option<PriorReference<'_>>,
    observed_at: Option<Timestamp>,
    staleness: EffectiveStaleness,
    catalogue: &Catalogue,
    theme: Theme,
) {
    let Some(prior) = reference else {
        return;
    };
    let source = match prior.source() {
        PriorReferenceSource::AcceptedLocal => Message::ReviewAcceptedSource,
        PriorReferenceSource::Uex => Message::ManualReference,
    };
    let sizes = crate::number_text::container_sizes(
        ContainerSize::ALL
            .into_iter()
            .filter(|size| prior.values().container_sizes.contains(size)),
    );
    let elapsed =
        observed_at.and_then(|now| now.millis().checked_sub(prior.modified_at().millis()));
    let age = manual_age::reference(elapsed.map(|millis| millis / 1_000), catalogue);
    let text = catalogue.manual_sizes(commodity, source, &sizes, &age);
    ui.add(egui::Label::new(TypeStyle::NUMERALS.text(text)).wrap());
    if elapsed.is_some_and(|millis| staleness.exceeded_by_millis(millis)) {
        manual_review_details::outdated_reference(ui, catalogue, theme);
    }
}
