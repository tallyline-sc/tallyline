// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded event delivery with a shutdown check between retries.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::time::Duration;
use tallyline_ui::api::model::BackgroundEvent;

const RETRY_DELAY: Duration = Duration::from_millis(100);

pub(crate) fn deliver(
    mut event: BackgroundEvent,
    outgoing: &SyncSender<BackgroundEvent>,
    wake: &impl Fn(),
    stop: &AtomicBool,
) -> bool {
    while !stop.load(Ordering::Acquire) {
        match outgoing.try_send(event) {
            Ok(()) => {
                wake();
                return true;
            }
            Err(TrySendError::Disconnected(_)) => return false,
            Err(TrySendError::Full(returned)) => {
                event = returned;
                std::thread::sleep(RETRY_DELAY);
            }
        }
    }
    false
}
