// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded shutdown of owned research workers.

use std::{
    sync::mpsc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Polling interval for owned child and worker status.
pub(super) const POLL: Duration = Duration::from_millis(25);

/// Waits for the worker to finish within the remaining shutdown time.
pub(super) fn finished_by<T>(worker: &JoinHandle<T>, deadline: Instant) -> bool {
    while !worker.is_finished() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return worker.is_finished();
        }
        thread::sleep(POLL.min(remaining));
    }
    true
}

/// Joins a pipe worker, retaining any unfinished shutdown in the process receipt.
pub(super) fn join_pipe<T>(
    worker: JoinHandle<Result<(), mpsc::SendError<T>>>,
    name: &str,
    deadline: Instant,
    failure: &mut Option<String>,
) -> Result<(), String> {
    if !finished_by(&worker, deadline) {
        *failure = Some(format!("{name} worker shutdown incomplete"));
        return Ok(());
    }
    worker
        .join()
        .map_err(|_| format!("{name} worker panicked"))?
        .map_err(|_| format!("{name} result receiver unavailable"))
}
