// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed references and an isolated draft updated through the reporting application.

#[path = "../../tests/resources/reporting.rs"]
mod reporting;

use reporting::{Fixed, Repository};
use tallyline_reference_data::api::model::{ReferenceSnapshot, UexEnvironment};
use tallyline_reporting::api::ReportingApplication;
use tallyline_reporting::api::model::ManualReview;
use tallyline_shared_kernel::api::Clock;
use tallyline_ui::api::model::{BackgroundEvent, GalleryOptions, ManualCommand};
use tallyline_ui::api::{Catalogue, ShellState};
use tallyline_workflows::api::model::AppSettings;

pub struct PriceExample {
    shell: ShellState,
    app: ReportingApplication<Repository, Fixed>,
    pending: Option<ManualCommand>,
}

impl PriceExample {
    pub fn major() -> Result<Self, Box<dyn std::error::Error>> {
        Self::new(reporting::review_prices("200", "100")?, Fixed::RECENT)
    }

    pub fn stale() -> Result<Self, Box<dyn std::error::Error>> {
        Self::new(reporting::outdated("101")?, Fixed::LATER)
    }

    fn new(
        (review, live): (ManualReview, ReferenceSnapshot),
        clock: Fixed,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let report = review.report();
        let mut shell = ShellState::default();
        shell.receive(BackgroundEvent::ReportsLoaded {
            reports: vec![report.clone()],
            selected: Some(report.id()),
        });
        shell.receive(BackgroundEvent::ReferenceUpdated {
            live,
            ptu: reporting::empty_snapshot(UexEnvironment::Ptu)?,
            observed_at: clock.now(),
        });
        Ok(Self {
            shell,
            app: ReportingApplication::new(Repository(report.clone()), clock),
            pending: None,
        })
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        options: &GalleryOptions,
        catalogue: &Catalogue,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let settings = AppSettings::from_persisted(options.theme, true)
            .with_ui_language(options.language)
            .with_ui_scale(options.scale);
        if self.shell.settings() != &settings {
            self.shell
                .receive(BackgroundEvent::SettingsLoaded(settings));
        }
        tallyline_ui::api::show_manual_values(ui, &mut self.shell, catalogue);
        let Some(command) = self
            .pending
            .take()
            .or_else(|| self.shell.manual_mut().take_command())
        else {
            return Ok(());
        };
        if options.hold_edits && matches!(command, ManualCommand::Edit { .. }) {
            self.pending = Some(command);
            return Ok(());
        }
        let event = self.execute(command)?;
        self.shell.receive(event);
        ui.ctx().request_repaint();
        Ok(())
    }

    fn execute(
        &mut self,
        command: ManualCommand,
    ) -> Result<BackgroundEvent, Box<dyn std::error::Error>> {
        match command {
            ManualCommand::Review(request) => {
                let expected = request.expected;
                Ok(match reporting::assess(&mut self.app, &request) {
                    Ok(review) => BackgroundEvent::ReportReviewed {
                        expected,
                        review: Box::new(review),
                        snapshot: request.snapshot,
                    },
                    Err(error) => BackgroundEvent::ReviewFailed {
                        id: request.id,
                        expected,
                        error,
                    },
                })
            }
            ManualCommand::Edit {
                request,
                id,
                expected,
                edits,
                snapshot,
            } => {
                let result = self
                    .app
                    .edit_batch(id, expected, &edits, &snapshot)
                    .map(Box::new);
                Ok(BackgroundEvent::ReportEditFinished {
                    request,
                    id,
                    expected,
                    result,
                })
            }
            ManualCommand::Create { .. }
            | ManualCommand::Inspect(_)
            | ManualCommand::Attachment(_) => {
                Err("Unexpected command outside the fixed draft".into())
            }
        }
    }
}
