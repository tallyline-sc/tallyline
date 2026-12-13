// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tallyline widget gallery with no external workers or persisted state.

#[path = "../../tests/resources/fonts.rs"]
mod fonts;
#[path = "gallery.rs"]
mod gallery;

use gallery::Gallery;

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.show(ui);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let files = fonts::font_files()?;
    let gallery = Gallery::new()?;
    eframe::run_native(
        "Tallyline",
        eframe::NativeOptions {
            renderer: eframe::Renderer::Wgpu,
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1000.0, 900.0])
                .with_min_inner_size([800.0, 640.0])
                .with_drag_and_drop(false),
            ..Default::default()
        },
        Box::new(move |creation| {
            tallyline_ui::api::configure_fonts(&creation.egui_ctx, files);
            Ok(Box::new(gallery))
        }),
    )?;
    Ok(())
}
