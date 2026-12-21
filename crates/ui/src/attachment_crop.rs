// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Source-scale review and keyboard controls for private screenshot regions.

use crate::api::Catalogue;
use crate::attachment_controls;
use crate::attachment_editor::ManualAttachmentAction;
use crate::attachment_image::AttachmentImage;
use crate::catalogue::Message;
use egui::Ui;
use tallyline_reporting::api::model::AttachmentRegion;
use tallyline_workflows::api::ManualAttachmentPreview;

#[derive(Default)]
enum Stage {
    #[default]
    Original,
    Repair,
    Edges,
    Review(AttachmentRegion),
}

#[derive(Default)]
pub(crate) struct CropEditor {
    stage: Stage,
    margins: [u32; 4],
    viewport: crate::attachment_viewport::Viewport,
    focus_insets: bool,
}

impl CropEditor {
    pub(crate) fn active(&self) -> bool {
        !matches!(self.stage, Stage::Original)
    }

    pub(crate) fn repair(&mut self) {
        *self = Self {
            stage: Stage::Repair,
            ..Self::default()
        };
    }

    pub(crate) fn repairing(&self) -> bool {
        matches!(self.stage, Stage::Repair)
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        image: &AttachmentImage,
        preview: &ManualAttachmentPreview,
    ) -> Option<ManualAttachmentAction> {
        let selection = match self.stage {
            Stage::Original | Stage::Repair => None,
            Stage::Edges => self.edges(ui, catalogue, preview),
            Stage::Review(area) => {
                ui.label(catalogue.label(Message::AttachmentCropReview));
                Some(area)
            }
        };
        self.viewport.show(
            ui,
            catalogue,
            image,
            selection,
            Message::AttachmentPreviewAlt,
        );
        if self.repairing() {
            if attachment_controls::action(ui, catalogue, Message::AttachmentRepair, true) {
                return Some(ManualAttachmentAction::ConfirmPreview(preview.clone()));
            }
            self.cancel_control(ui, catalogue);
            return None;
        }
        if matches!(self.stage, Stage::Edges) {
            if attachment_controls::action(
                ui,
                catalogue,
                Message::AttachmentReviewCrop,
                selection.is_some(),
            ) && let Some(area) = selection
            {
                self.stage = Stage::Review(area);
                self.viewport.rewind();
            }
        } else if attachment_controls::action(
            ui,
            catalogue,
            Message::AttachmentConfirmPreview,
            true,
        ) {
            return Some(match selection {
                Some(region) => ManualAttachmentAction::ConfirmCrop {
                    preview: preview.clone(),
                    region,
                },
                None => ManualAttachmentAction::ConfirmPreview(preview.clone()),
            });
        }
        let adjusting = self.active();
        let change = match self.stage {
            Stage::Original => Some(Message::AttachmentTrim),
            Stage::Review(_) => Some(Message::AttachmentEditCrop),
            Stage::Edges | Stage::Repair => None,
        };
        if let Some(key) = change
            && attachment_controls::action(ui, catalogue, key, true)
        {
            self.stage = Stage::Edges;
            self.focus_insets = true;
        }
        if adjusting {
            self.cancel_control(ui, catalogue);
        }
        None
    }

    pub(crate) fn cancel_control(&mut self, ui: &mut Ui, catalogue: &Catalogue) {
        if self.active()
            && attachment_controls::action(ui, catalogue, Message::AttachmentCancelCrop, true)
        {
            *self = Self::default();
        }
    }

    fn edges(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        preview: &ManualAttachmentPreview,
    ) -> Option<AttachmentRegion> {
        let width = preview.raster().width();
        let height = preview.raster().height();
        ui.label(catalogue.label(Message::AttachmentTrimHelp));
        let labels = [
            (Message::AttachmentTrimLeft, width),
            (Message::AttachmentTrimTop, height),
            (Message::AttachmentTrimRight, width),
            (Message::AttachmentTrimBottom, height),
        ];
        for (value, (key, limit)) in self.margins.iter_mut().zip(labels) {
            let response = attachment_controls::pixel_input(ui, catalogue, key, value, limit - 1);
            if self.focus_insets {
                response.request_focus();
                self.focus_insets = false;
            }
        }
        let [left, top, right, bottom] = self.margins;
        if self.margins == [0; 4] {
            ui.label(catalogue.label(Message::AttachmentNoCrop));
            return None;
        }
        let area = AttachmentRegion::new(
            left,
            top,
            width.saturating_sub(left).saturating_sub(right),
            height.saturating_sub(top).saturating_sub(bottom),
        )
        .ok();
        if area.is_none() {
            ui.label(catalogue.label(Message::AttachmentInvalidCrop));
        }
        area
    }
}
