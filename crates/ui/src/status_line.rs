// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! A wrapping status label with a matching symbol and theme colour.

use crate::shell_metrics;
use egui::accesskit::Live;
use tallyline_egui::symbols::Symbol;

pub(crate) fn announce(
    ui: &mut egui::Ui,
    text: &str,
    icon: Symbol,
    tone: &str,
    theme: tallyline_egui::Theme,
) -> egui::Response {
    let response = show(ui, text, icon, tone, theme);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_live(Live::Polite));
    response
}

pub(crate) fn show(
    ui: &mut egui::Ui,
    text: &str,
    symbol: Symbol,
    tone: &str,
    theme: tallyline_egui::Theme,
) -> egui::Response {
    let colour = theme
        .palette()
        .color(tone)
        .unwrap_or_else(|| ui.visuals().text_color());
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(shell_metrics::ICON, shell_metrics::ICON),
            egui::Sense::hover(),
        );
        symbol.paint(ui.painter(), rect, colour);
        ui.add(egui::Label::new(tallyline_egui::TypeStyle::BODY.text(text).color(colour)).wrap())
    })
    .inner
}
