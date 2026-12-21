// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Serial, on-demand inspection of imported captures and inventory selectors.

mod inspection;
mod ocr_host;
mod save;

pub(crate) use inspection::Inspection;
use inspection::Pending;
use save::Save;

use std::cell::LazyCell;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::time::Instant;
use tallyline_adapter_ocr::api::model::{
    OcrRuntime, OcrRuntimeLoadToken, OcrRuntimeSettings, SmallOcrAssets, SmallOcrReader,
    SmallSessionState,
};
use tallyline_app::api::{self, CpuWorker};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::ImageRaster;
use tallyline_ui::api::model::{BackgroundEvent, CaptureInspection};
use tallyline_workflows::api::model::{
    AnchorLines, AnchorReadError, LayoutRefusal, OcrDraftError, PanelCopyFailure, ShopLines,
};
use tallyline_workflows::api::{ShopDetector, TextDetector};

pub(crate) struct LocationWorker {
    initial: Option<Initial>,
    running: Option<Running>,
    pending: Option<Pending>,
}

struct Initial {
    token: OcrRuntimeLoadToken,
    save: Save,
}

struct Running {
    requests: SyncSender<Inspection>,
    replies: Receiver<BackgroundEvent>,
    stop: Arc<AtomicBool>,
    worker: CpuWorker<()>,
}

impl LocationWorker {
    pub(crate) fn try_new(token: OcrRuntimeLoadToken, data: &Path) -> io::Result<Self> {
        Ok(Self {
            initial: Some(Initial {
                token,
                save: Save::try_new(data)?,
            }),
            running: None,
            pending: None,
        })
    }

    pub(crate) fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn submit(&mut self, request: Inspection) -> Option<BackgroundEvent> {
        let ticket = request.pending();
        if let Some(initial) = self.initial.take() {
            self.running = Running::start(initial).ok();
        }
        let Some(running) = &self.running else {
            return Some(ticket.unavailable());
        };
        if self.busy() || running.requests.try_send(request).is_err() {
            return Some(ticket.unavailable());
        }
        self.pending = Some(ticket);
        None
    }

    pub(crate) fn poll(&mut self) -> Option<BackgroundEvent> {
        let ticket = self.pending?;
        let event = match self.running.as_ref()?.replies.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Disconnected) => ticket.unavailable(),
            Err(TryRecvError::Empty) => return None,
        };
        self.pending = None;
        Some(event)
    }

    pub(crate) fn finish(self) -> io::Result<()> {
        if let Some(running) = self.running {
            running.stop.store(true, Ordering::Release);
            drop(running.requests);
            drop(running.replies);
            running.worker.finish()?;
        }
        Ok(())
    }
}

impl Running {
    fn start(initial: Initial) -> io::Result<Self> {
        let (requests, incoming) = mpsc::sync_channel(1);
        let (outgoing, replies) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let worker = CpuWorker::start("tallyline-location", move || {
            run(initial, &incoming, &outgoing, &stopping);
        })?;
        Ok(Self {
            requests,
            replies,
            worker,
            stop,
        })
    }
}

fn run(
    initial: Initial,
    requests: &Receiver<Inspection>,
    replies: &SyncSender<BackgroundEvent>,
    stop: &AtomicBool,
) {
    let Initial {
        mut token,
        mut save,
    } = initial;
    let settings = OcrRuntimeSettings::default();
    let start = Instant::now();
    let assets = LazyCell::new(packaged_assets);
    let mut initialise =
        Some(|| OcrRuntime::load(&mut token, ocr_host::checks(|_| Ok(()), |_| {})));
    let mut reader = None;
    let mut last_read = None;
    while let Some(request) = next(requests, &mut reader, last_read, settings) {
        if stop.load(Ordering::Acquire) {
            break;
        }
        if request.needs_reader()
            && let Some(load) = initialise.take()
        {
            reader = assets
                .as_ref()
                .map(|verified| SmallOcrReader::new(verified, settings, || start.elapsed(), load));
        }
        let mut detector = Detector {
            reader: reader.as_mut(),
            stop,
            last_read: &mut last_read,
        };
        if replies
            .try_send(detector.inspect(request, &mut save))
            .is_err()
        {
            break;
        }
    }
}

struct Detector<'worker, 'assets> {
    reader: Option<&'worker mut SmallOcrReader<'assets>>,
    stop: &'worker AtomicBool,
    last_read: &'worker mut Option<Instant>,
}

impl Detector<'_, '_> {
    fn inspect(&mut self, task: Inspection, save: &mut Save) -> BackgroundEvent {
        match task {
            Inspection::PanelUsage(data) => {
                let stopped = || self.stop.load(Ordering::Acquire);
                let result = tallyline_adapter_storage::api::ocr_panel_owners(
                    &data.join("tallyline.db"),
                    stopped,
                )
                .map_err(|_| PanelCopyFailure::Unavailable)
                .and_then(|owners| {
                    tallyline_adapter_files::api::ocr_panel_usage(&data, owners, stopped)
                });
                BackgroundEvent::PanelUsageChecked(result)
            }
            Inspection::Selector(check) => BackgroundEvent::LocationChecked {
                ticket: check.ticket(),
                hints: check.read(|image| {
                    let reader = self.reader.as_deref_mut()?;
                    match reader.read_line(image) {
                        Ok(line) => {
                            *self.last_read = Some(Instant::now());
                            Some(line.text)
                        }
                        Err(_) => {
                            reader.close_sessions();
                            None
                        }
                    }
                }),
            },
            Inspection::Shop(check) => BackgroundEvent::ShopChecked {
                ticket: check.ticket(),
                rows: check.read(self),
            },
            Inspection::Terminals(check) => check.assess(crate::update_wiring::SystemClock.now()),
            Inspection::Group(check) => check.assess(crate::update_wiring::SystemClock.now()),
            Inspection::Combine(request) => BackgroundEvent::OcrCombined {
                ticket: request.ticket,
                result: save.combine(&request, self.stop),
            },
            Inspection::Split(request) => BackgroundEvent::OcrSplit {
                ticket: request.ticket,
                result: save.split(&request, self.stop),
            },
            Inspection::Order(request) => BackgroundEvent::OcrPagesOrdered {
                ticket: request.ticket,
                result: save.order(&request.pair, self.stop),
            },
            Inspection::Compare(check) => check.assess(crate::update_wiring::SystemClock.now()),
            Inspection::Save { request, reserve } => BackgroundEvent::OcrSaved {
                ticket: request.ticket(),
                result: save.create(&request, reserve, self.stop),
            },
            Inspection::Panels {
                request,
                data,
                page,
            } => BackgroundEvent::OcrPanelsOpened {
                request,
                result: tallyline_adapter_files::api::read_ocr_panels(&data, &page)
                    .map(Box::new)
                    .map_err(OcrDraftError::Evidence),
            },
            Inspection::Capture { file, request } => {
                let detector: Option<&mut dyn TextDetector> = match request.operation {
                    CaptureInspection::Locate => Some(self),
                    CaptureInspection::Correct(_) => None,
                };
                BackgroundEvent::CaptureReviewed {
                    ticket: request.ticket,
                    result: api::inspect_capture(file, request, detector),
                }
            }
        }
    }
}

impl ShopDetector for Detector<'_, '_> {
    fn read_shop(
        &mut self,
        shop: &ImageRaster,
        lines: &mut ShopLines<'_>,
    ) -> Result<(), LayoutRefusal> {
        if self.stop.load(Ordering::Acquire) {
            return Err(LayoutRefusal::Detector);
        }
        let reader = self.reader.as_deref_mut().ok_or(LayoutRefusal::Detector)?;
        let result = reader.read_shop(shop, lines);
        *self.last_read = Some(Instant::now());
        result
    }
}

impl TextDetector for Detector<'_, '_> {
    fn read_tile(
        &mut self,
        tile: &ImageRaster,
        lines: &mut AnchorLines<'_>,
    ) -> Result<(), AnchorReadError> {
        if self.stop.load(Ordering::Acquire) {
            return Err(AnchorReadError::Detector);
        }
        let reader = self
            .reader
            .as_deref_mut()
            .ok_or(AnchorReadError::Detector)?;
        let result = reader.read_tile(tile, lines);
        *self.last_read = Some(Instant::now());
        result
    }
}

fn next(
    requests: &Receiver<Inspection>,
    reader: &mut Option<SmallOcrReader<'_>>,
    last_read: Option<Instant>,
    settings: OcrRuntimeSettings,
) -> Option<Inspection> {
    if let (Some(reader), Some(last)) = (reader, last_read)
        && reader.session_state() != SmallSessionState::Empty
    {
        let remaining = settings.idle_close_after().saturating_sub(last.elapsed());
        if !remaining.is_zero() {
            match requests.recv_timeout(remaining) {
                Ok(request) => return Some(request),
                Err(RecvTimeoutError::Disconnected) => return None,
                Err(RecvTimeoutError::Timeout) => (),
            }
        }
        reader.close_sessions();
    }
    requests.recv().ok()
}

fn packaged_assets() -> Option<SmallOcrAssets> {
    let executable = std::env::current_exe().ok()?.canonicalize().ok()?;
    SmallOcrAssets::load(&executable.parent()?.join("assets/ocr/small")).ok()
}
