// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Native gallery presentation with session-only preferences and synthetic examples.

#[path = "group.rs"]
mod group;
#[path = "price.rs"]
mod price;
#[path = "../../tests/resources/gallery_queue.rs"]
mod queue;
#[path = "../../../workflows/tests/cargo_review/terminal.rs"]
pub(super) mod terminal;

use price::PriceExample;
use tallyline_egui::{Density, Motion, Theme};
use tallyline_ui::api::model::{GalleryOptions, GalleryScene, QueueCommand, SubmissionQueue};
use tallyline_ui::api::{self, Catalogue};

enum Example {
    Price(Box<PriceExample>),
    Group(api::GroupReviewPanel),
    Queue(Box<SubmissionQueue>),
    Preview(Box<QueueCommand>),
    Unavailable,
}

impl Example {
    fn new(scene: GalleryScene) -> Result<Self, Box<dyn std::error::Error>> {
        let queue = match scene {
            GalleryScene::Major => return Ok(Self::Price(Box::new(PriceExample::major()?))),
            GalleryScene::Stale => return Ok(Self::Price(Box::new(PriceExample::stale()?))),
            GalleryScene::Group => return Ok(Self::Group(group::example()?)),
            GalleryScene::Recovery => queue::recovery()?,
            GalleryScene::Partial => queue::partial()?,
            GalleryScene::Withdrawal => queue::withdrawal()?,
        };
        Ok(Self::Queue(Box::new(queue)))
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        options: &GalleryOptions,
        catalogue: &Catalogue,
        theme: Theme,
        reset: &egui::Response,
    ) {
        match self {
            Self::Price(example) => {
                if example.show(ui, options, catalogue).is_err() {
                    *self = Self::Unavailable;
                    reset.request_focus();
                    ui.ctx().request_repaint();
                }
            }
            Self::Group(group) => api::show_group_review(ui, catalogue, group),
            Self::Queue(queue) => {
                if let Some(command) = api::show_submission_queue(ui, queue, catalogue, theme) {
                    *self = Self::Preview(Box::new(command));
                    reset.request_focus();
                    ui.ctx().request_repaint();
                }
            }
            Self::Preview(command) => api::show_gallery_preview(ui, command, catalogue),
            Self::Unavailable => api::show_gallery_failure(ui, catalogue),
        }
    }
}

pub struct Gallery {
    catalogue: Catalogue,
    options: GalleryOptions,
    applied: Option<(Theme, Density)>,
    example: Example,
    generation: u64,
}

impl Gallery {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let options = GalleryOptions::default();
        Ok(Self {
            catalogue: Catalogue::english()?,
            applied: None,
            example: Example::new(options.scene)?,
            options,
            generation: 0,
        })
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let theme = self.apply_display(ui);
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.content(ui, theme));
        });
    }

    fn content(&mut self, ui: &mut egui::Ui, theme: Theme) {
        let catalogue = self.catalogue.for_language(self.options.language);
        let scene = self.options.scene;
        let reset = api::show_gallery_controls(ui, &mut self.options, &catalogue);
        ui.separator();
        if reset.clicked() || self.options.scene != scene {
            self.example = Example::new(self.options.scene).unwrap_or(Example::Unavailable);
            self.generation = self.generation.wrapping_add(1);
            self.options.hold_edits = false;
        }
        ui.push_id(self.generation, |ui| {
            self.example
                .show(ui, &self.options, &catalogue, theme, &reset)
        });
    }

    fn apply_display(&mut self, ui: &mut egui::Ui) -> Theme {
        let theme = tallyline_ui::api::resolve_theme(self.options.theme, None);
        let density = self.options.density;
        if self.applied != Some((theme, density)) {
            ui.ctx().set_theme(match theme {
                Theme::Light => egui::ThemePreference::Light,
                Theme::Dark | Theme::HighContrast => egui::ThemePreference::Dark,
            });
            tallyline_egui::apply_theme(ui.ctx(), theme, density, Motion::Reduced);
            self.applied = Some((theme, density));
        }
        ui.ctx()
            .set_zoom_factor(f32::from(self.options.scale.percent()) / 100.);
        ui.set_style(ui.ctx().global_style());
        theme
    }
}
