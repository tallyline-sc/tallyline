// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Temporary image renderer refusal for drawn controls.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) fn withheld(ctx: &egui::Context) -> Arc<AtomicBool> {
    let available = Arc::new(AtomicBool::new(false));
    let renderer = available.clone();
    // Keep egui's font atlas valid while withholding image textures from the editor.
    ctx.on_begin_pass(
        "image support",
        Arc::new(move |ui| {
            if !renderer.load(Ordering::Relaxed) {
                ui.input_mut(|input| input.max_texture_side = 0);
            }
        }),
    );
    ctx.on_end_pass(
        "image support",
        Arc::new(|ui| {
            ui.input_mut(|input| input.max_texture_side = 4096);
        }),
    );
    available
}
