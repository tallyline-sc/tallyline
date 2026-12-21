// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! App-owned reference runtime, cache owner and cancellable public GET scheduling.

use crate::import_versions::{self, ImportEvents, Request, VersionRequests};
use std::collections::VecDeque;
use std::io;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError},
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tallyline_adapter_uex::api::ReadError;
use tallyline_reference_data::api::model::{Endpoint, RefreshError, UexEnvironment};
use tallyline_reference_data::api::{
    ReferenceApplication, ReferenceDataCache, ReferenceDataFetcher,
};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{TerminalId, Timestamp};
use tallyline_ui::api::model::{
    BackgroundEvent, BackgroundFailure, ReferenceCommand, ReferenceDiagnostic,
};

use tallyline_workflows::api::model::VersionStampMaxAge;

type HistoryReader = Box<
    dyn FnMut() -> io::Result<tallyline_reference_data::api::model::AcceptedPriorHistory> + Send,
>;

const CONTROL_POLL: Duration = Duration::from_millis(100);
const RETRY_CHECK: Duration = Duration::from_secs(60);

/// Owns the reference runtime and cache until explicit shutdown or drop has joined it.
pub struct ReferenceWorker {
    imports: ImportEvents,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<io::Result<()>>>,
}
impl ReferenceWorker {
    /// Starts a bounded reference worker that publishes cache data before requesting HTTP data.
    ///
    /// The caller holds the writer lease through this handle's joined lifetime.
    ///
    /// # Errors
    /// Returns a thread creation failure.
    pub fn start<S, C, F, E>(
        store: S,
        clock: C,
        incoming: Receiver<ReferenceCommand>,
        outgoing: SyncSender<BackgroundEvent>,
        make_fetcher: impl FnMut() -> Result<F, E> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self>
    where
        S: ReferenceDataCache + Send + 'static,
        S::Error: std::fmt::Display,
        C: Clock + Send + 'static,
        F: ReferenceDataFetcher<Error = ReadError>,
    {
        Self::start_configured(
            store,
            clock,
            (incoming, outgoing),
            make_fetcher,
            wake,
            (None, None),
        )
    }
    /// Publishes actual durable local acceptance history on the verified below-normal owner.
    /// An unavailable history refuses publication instead of substituting empty reference data.
    ///
    /// # Errors
    /// Returns thread creation failure; cache, priority and history failures surface on join.
    pub fn start_with_history<S, C, F, E>(
        store: S,
        clock: C,
        channels: (Receiver<ReferenceCommand>, SyncSender<BackgroundEvent>),
        make_fetcher: impl FnMut() -> Result<F, E> + Send + 'static,
        history: impl FnMut() -> io::Result<tallyline_reference_data::api::model::AcceptedPriorHistory>
        + Send
        + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self>
    where
        S: ReferenceDataCache + Send + 'static,
        S::Error: std::fmt::Display,
        C: Clock + Send + 'static,
        F: ReferenceDataFetcher<Error = ReadError>,
    {
        Self::start_configured(
            store,
            clock,
            channels,
            make_fetcher,
            wake,
            (Some(Box::new(history)), None),
        )
    }
    /// Acknowledges release refresh attempts after each required response or offline failure.
    ///
    /// # Errors
    /// Returns thread creation failure; worker failures close the completion capability.
    pub fn start_with_history_and_refresh<S, C, F, E>(
        store: S,
        clock: C,
        channels: (Receiver<ReferenceCommand>, SyncSender<BackgroundEvent>),
        make_fetcher: impl FnMut() -> Result<F, E> + Send + 'static,
        history: impl FnMut() -> io::Result<tallyline_reference_data::api::model::AcceptedPriorHistory>
        + Send
        + 'static,
        refresh: crate::api::ReleaseReferenceOwner,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self>
    where
        S: ReferenceDataCache + Send + 'static,
        S::Error: std::fmt::Display,
        C: Clock + Send + 'static,
        F: ReferenceDataFetcher<Error = ReadError>,
    {
        Self::start_configured(
            store,
            clock,
            channels,
            make_fetcher,
            wake,
            (Some(Box::new(history)), Some(refresh)),
        )
    }
    fn start_configured<S, C, F, E>(
        store: S,
        clock: C,
        channels: (Receiver<ReferenceCommand>, SyncSender<BackgroundEvent>),
        make_fetcher: impl FnMut() -> Result<F, E> + Send + 'static,
        wake: impl Fn() + Send + 'static,
        mut release: (
            Option<HistoryReader>,
            Option<crate::api::ReleaseReferenceOwner>,
        ),
    ) -> io::Result<Self>
    where
        S: ReferenceDataCache + Send + 'static,
        S::Error: std::fmt::Display,
        C: Clock + Send + 'static,
        F: ReferenceDataFetcher<Error = ReadError>,
    {
        let (incoming, outgoing) = channels;
        let (imports, requests) = import_versions::channel(outgoing.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let worker = crate::executor::spawn("tallyline-reference", move || {
            let result = tallyline_adapter_platform::api::lower_worker_priority().and_then(|_| {
                run(
                    store,
                    clock,
                    (&incoming, &outgoing, &requests),
                    make_fetcher,
                    &wake,
                    &stopping,
                    &mut release,
                )
            });
            if result.is_err() {
                if outgoing
                    .try_send(BackgroundEvent::Failure(
                        BackgroundFailure::ReferenceUnavailable,
                    ))
                    .is_ok()
                {
                    wake();
                } else {
                    tracing::warn!("Reference worker failure could not be displayed");
                }
            }
            result
        })?;
        Ok(Self {
            imports,
            stop,
            worker: Some(worker),
        })
    }
    /// Sets the saved limit for subsequent scans without changing a running batch.
    pub fn set_import_version_age(&mut self, age: VersionStampMaxAge) {
        self.imports.set_version_age(age);
    }

    /// Couples each scan to this owner's version checks and ordered desktop events.
    #[must_use]
    pub fn imports(&self) -> ImportEvents {
        self.imports.clone()
    }
    /// Cancels pending read work and waits until the cache connection is closed.
    ///
    /// # Errors
    /// Returns a worker panic, cache failure or runtime initialisation failure.
    pub fn finish(mut self) -> io::Result<()> {
        self.join()
    }
    fn join(&mut self) -> io::Result<()> {
        self.stop.store(true, Ordering::Release);
        match self.worker.take() {
            Some(worker) => worker
                .join()
                .map_err(|_| io::Error::other("reference worker terminated unexpectedly"))?,
            None => Ok(()),
        }
    }
}
impl Drop for ReferenceWorker {
    fn drop(&mut self) {
        if let Err(error) = self.join() {
            tracing::error!(%error,"Reference worker shutdown failed");
        }
    }
}
struct BorrowedClock<'a, C>(&'a C);
impl<C: Clock> Clock for BorrowedClock<'_, C> {
    fn now(&self) -> Timestamp {
        self.0.now()
    }
}
#[derive(Default)]
struct Pending {
    publish: bool,
    refresh: bool,
    terminal: Option<TerminalId>,
}
impl Pending {
    fn receive(&mut self, command: ReferenceCommand) {
        match command {
            ReferenceCommand::PublishCached => self.publish = true,
            ReferenceCommand::Refresh => self.refresh = true,
            ReferenceCommand::OpenTerminal(id) => self.terminal = Some(id),
        }
    }
}
fn run<S, C, F, E>(
    store: S,
    clock: C,
    channels: (
        &Receiver<ReferenceCommand>,
        &SyncSender<BackgroundEvent>,
        &VersionRequests,
    ),
    mut make_fetcher: impl FnMut() -> Result<F, E>,
    wake: &impl Fn(),
    stop: &AtomicBool,
    release: &mut (
        Option<HistoryReader>,
        Option<crate::api::ReleaseReferenceOwner>,
    ),
) -> io::Result<()>
where
    S: ReferenceDataCache,
    S::Error: std::fmt::Display,
    C: Clock,
    F: ReferenceDataFetcher<Error = ReadError>,
{
    let (incoming, outgoing, requests) = channels;
    let (history, refresh) = release;
    let mut application = ReferenceApplication::load(store, BorrowedClock(&clock))
        .map_err(|error| io::Error::other(error.to_string()))?;
    if !snapshot(&application, &clock, outgoing, wake, stop, history)? {
        return Ok(());
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut fetcher = None;
    let mut work = VecDeque::from(application.due());
    if !work.contains(&Endpoint::GameVersions) {
        work.push_back(Endpoint::GameVersions);
    }
    let mut active = None;
    let mut pending = Pending::default();
    let mut next_check = Instant::now() + RETRY_CHECK;
    while !stop.load(Ordering::Acquire) {
        match incoming.try_recv() {
            Ok(command) => pending.receive(command),
            Err(TryRecvError::Empty) => (),
            Err(TryRecvError::Disconnected) => return Ok(()),
        }
        if pending.publish {
            pending.publish = false;
            if !snapshot(&application, &clock, outgoing, wake, stop, history)? {
                return Ok(());
            }
        }
        if pending.refresh {
            work = VecDeque::from([
                Endpoint::Commodities,
                Endpoint::Terminals,
                Endpoint::GameVersions,
                Endpoint::StatusLevels,
                Endpoint::Parameters,
            ]);
            if let Some(id) = active {
                work.push_front(Endpoint::TerminalPriors(id));
            }
            pending.refresh = false;
        }
        if let Some(id) = pending.terminal.take() {
            active = Some(id);
            if application.terminal_priors_due(id) {
                let endpoint = Endpoint::TerminalPriors(id);
                if !work.contains(&endpoint) {
                    work.push_front(endpoint);
                }
            } else if !snapshot(&application, &clock, outgoing, wake, stop, history)? {
                return Ok(());
            }
        }
        if let Some(refresh) = refresh {
            refresh.schedule(&mut work);
        }
        let shared_versions = work.contains(&Endpoint::GameVersions);
        let mut import =
            requests.schedule(&mut work, |age| application.versions_due_for_import(age));
        if let Some(endpoint) = work.pop_front() {
            if fetcher.is_none() {
                fetcher = make_fetcher().ok();
            }
            if let Some(fetcher) = &fetcher {
                if !crate::worker_event::deliver(
                    BackgroundEvent::ReferenceRefreshStarted,
                    outgoing,
                    wake,
                    stop,
                ) {
                    return Ok(());
                }
                let exclusive = import.as_ref().filter(|_| !shared_versions);
                let response = match runtime.block_on(fetch(
                    || fetcher.fetch(endpoint),
                    incoming,
                    &mut pending,
                    stop,
                    exclusive,
                )) {
                    Attempt::Stopped => return Ok(()),
                    Attempt::Abandoned => {
                        if !snapshot(&application, &clock, outgoing, wake, stop, history)? {
                            return Ok(());
                        }
                        continue;
                    }
                    Attempt::Completed(result) => result,
                };
                if endpoint == Endpoint::GameVersions {
                    import = import.or_else(|| requests.take());
                }
                match response {
                    Ok(data) => match application.refreshed(data) {
                        Ok(event) => {
                            if event.endpoint == Endpoint::GameVersions
                                && !crate::worker_event::deliver(
                                    BackgroundEvent::GameVersionsObserved(event),
                                    outgoing,
                                    wake,
                                    stop,
                                )
                            {
                                return Ok(());
                            }
                        }
                        Err(RefreshError::Storage(_)) => application.refresh_failed(endpoint),
                        Err(RefreshError::VersionConflict) => {
                            application.refresh_failed(endpoint);
                            if !crate::worker_event::deliver(
                                BackgroundEvent::GameVersionsRejected,
                                outgoing,
                                wake,
                                stop,
                            ) {
                                return Ok(());
                            }
                        }
                    },
                    Err(error) => {
                        application.refresh_failed(endpoint);
                        if let ReadError::NotJson {
                            http_status,
                            cf_ray,
                        } = error
                            && !crate::worker_event::deliver(
                                BackgroundEvent::ReferenceDiagnostic(ReferenceDiagnostic {
                                    http_status,
                                    cf_ray,
                                    observed_at: clock.now(),
                                }),
                                outgoing,
                                wake,
                                stop,
                            )
                        {
                            return Ok(());
                        }
                    }
                }
            } else {
                if endpoint == Endpoint::GameVersions || work.contains(&Endpoint::GameVersions) {
                    import = import.or_else(|| requests.take());
                }
                application.refresh_failed(endpoint);
                for endpoint in work.drain(..) {
                    application.refresh_failed(endpoint);
                    if let Some(refresh) = refresh {
                        refresh.attempted(endpoint);
                    }
                }
            }
            if !snapshot(&application, &clock, outgoing, wake, stop, history)? {
                return Ok(());
            }
            if let Some(request) = import {
                request.complete();
            }
            if let Some(refresh) = refresh {
                refresh.attempted(endpoint);
                refresh.acknowledge();
            }
            next_check = Instant::now() + RETRY_CHECK;
            continue;
        }
        match incoming.recv_timeout(CONTROL_POLL) {
            Ok(command) => pending.receive(command),
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {
                if Instant::now() >= next_check {
                    work = VecDeque::from(application.due());
                    if let Some(id) = active
                        && application.terminal_priors_due(id)
                        && !work.contains(&Endpoint::TerminalPriors(id))
                    {
                        work.push_front(Endpoint::TerminalPriors(id));
                    }
                    next_check = Instant::now() + RETRY_CHECK;
                }
            }
        }
    }
    Ok(())
}
enum Attempt<T> {
    Stopped,
    Abandoned,
    Completed(T),
}

async fn fetch<T, F: Future<Output = T>>(
    start: impl FnOnce() -> F,
    incoming: &Receiver<ReferenceCommand>,
    pending: &mut Pending,
    stop: &AtomicBool,
    exclusive: Option<&Request>,
) -> Attempt<T> {
    if exclusive.is_some_and(|request| !request.waiting()) {
        return Attempt::Abandoned;
    }
    let mut future = std::pin::pin!(start());
    while !stop.load(Ordering::Acquire) {
        if exclusive.is_some_and(|request| !request.waiting()) {
            return Attempt::Abandoned;
        }
        match tokio::time::timeout(CONTROL_POLL, future.as_mut()).await {
            Ok(response) => return Attempt::Completed(response),
            Err(_) => match incoming.try_recv() {
                Ok(command) => pending.receive(command),
                Err(TryRecvError::Empty) => (),
                Err(TryRecvError::Disconnected) => return Attempt::Stopped,
            },
        }
    }
    Attempt::Stopped
}
fn snapshot<S: ReferenceDataCache, C: Clock>(
    application: &ReferenceApplication<S, BorrowedClock<'_, C>>,
    clock: &C,
    outgoing: &SyncSender<BackgroundEvent>,
    wake: &impl Fn(),
    stop: &AtomicBool,
    history: &mut Option<HistoryReader>,
) -> io::Result<bool> {
    let mut live = application.snapshot(UexEnvironment::Live);
    let mut ptu = application.snapshot(UexEnvironment::Ptu);
    if let Some(read) = history {
        let history = read()?;
        live = live
            .with_local_priors(&history.active(UexEnvironment::Live))
            .map_err(|_| io::Error::other("local reference projection is invalid"))?;
        ptu = ptu
            .with_local_priors(&history.active(UexEnvironment::Ptu))
            .map_err(|_| io::Error::other("local reference projection is invalid"))?;
    }
    Ok(crate::worker_event::deliver(
        BackgroundEvent::ReferenceUpdated {
            live,
            ptu,
            observed_at: clock.now(),
        },
        outgoing,
        wake,
        stop,
    ))
}
