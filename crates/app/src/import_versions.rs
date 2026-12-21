// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One bounded freshness check between durable admission and the first desktop image.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};
use tallyline_reference_data::api::model::Endpoint;
use tallyline_ui::api::model::{BackgroundEvent, FolderTicket};
use tallyline_workflows::api::model::VersionStampMaxAge;

const MAX_WAIT: Duration = Duration::from_secs(30);

/// Routes a scan through the same desktop queue as the reference owner.
#[derive(Clone)]
pub struct ImportEvents {
    pub(crate) outgoing: SyncSender<BackgroundEvent>,
    pub(crate) ticket: Option<FolderTicket>,
    requests: Option<SyncSender<Request>>,
    max_age: Duration,
    timeout: Duration,
}

impl ImportEvents {
    /// Publishes against local history alone when no reference owner is available.
    #[must_use]
    pub fn offline(outgoing: SyncSender<BackgroundEvent>) -> Self {
        Self {
            outgoing,
            requests: None,
            ticket: None,
            max_age: VersionStampMaxAge::default().duration(),
            timeout: MAX_WAIT,
        }
    }

    pub(crate) fn set_version_age(&mut self, age: VersionStampMaxAge) {
        self.max_age = age.duration();
    }

    /// Tightens the saved observation lifetime and the positive wait limit for this scan.
    #[must_use]
    pub fn with_limits(mut self, max_age: Duration, timeout: Duration) -> Option<Self> {
        if max_age > self.max_age || timeout.is_zero() || timeout > self.timeout {
            return None;
        }
        self.max_age = max_age;
        self.timeout = timeout;
        Some(self)
    }

    pub(crate) fn before_first_image(&self, poll: Duration, cancelled: impl Fn() -> bool) {
        let Some(requests) = &self.requests else {
            return;
        };
        let (done, reply) = mpsc::sync_channel(1);
        let waiting = Arc::new(());
        let deadline = Instant::now() + self.timeout;
        let mut request = Request {
            max_age: self.max_age,
            deadline,
            waiting: Arc::downgrade(&waiting),
            done,
        };
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if cancelled() || remaining.is_zero() {
                return;
            }
            match requests.try_send(request) {
                Ok(()) => break,
                Err(TrySendError::Disconnected(_)) => return,
                Err(TrySendError::Full(unsent)) => {
                    request = unsent;
                    std::thread::sleep(poll.min(remaining));
                }
            }
        }
        while !cancelled() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return;
            }
            match reply.recv_timeout(poll.min(remaining)) {
                Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => (),
            }
        }
    }
}

pub(crate) struct Request {
    max_age: Duration,
    deadline: Instant,
    waiting: Weak<()>,
    done: SyncSender<()>,
}

impl Request {
    pub(crate) fn waiting(&self) -> bool {
        Instant::now() < self.deadline && self.waiting.upgrade().is_some()
    }

    pub(crate) fn complete(self) {
        if self.done.try_send(()).is_err() {
            tracing::debug!("Import no longer waiting for versions");
        }
    }
}

pub(crate) struct VersionRequests(Receiver<Request>);

impl VersionRequests {
    pub(crate) fn take(&self) -> Option<Request> {
        self.0.try_recv().ok().filter(Request::waiting)
    }

    pub(crate) fn schedule(
        &self,
        work: &mut VecDeque<Endpoint>,
        due: impl FnOnce(Duration) -> bool,
    ) -> Option<Request> {
        let request = self.take()?;
        if !due(request.max_age) {
            request.complete();
            return None;
        }
        work.retain(|endpoint| *endpoint != Endpoint::GameVersions);
        work.push_front(Endpoint::GameVersions);
        Some(request)
    }
}

pub(crate) fn channel(outgoing: SyncSender<BackgroundEvent>) -> (ImportEvents, VersionRequests) {
    let (send, receive) = mpsc::sync_channel(1);
    let events = ImportEvents {
        requests: Some(send),
        ..ImportEvents::offline(outgoing)
    };
    (events, VersionRequests(receive))
}
