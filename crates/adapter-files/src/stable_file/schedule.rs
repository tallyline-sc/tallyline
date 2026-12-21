// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Monotonic time budget shared by observations and decoder admission.

use std::time::Duration;

/// Monotonic scheduling and cancellation for one candidate on an intake worker.
pub trait ImportControl {
    /// Returns elapsed time since the candidate was first seen.
    fn elapsed(&self) -> Duration;

    /// Waits until the given elapsed time or cancellation.
    fn wait_until(&self, deadline: Duration);

    /// Reports whether the user cancelled the job or its source became stale.
    fn cancelled(&self) -> bool;
}

pub(super) const DEADLINE: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct Budget {
    last: Duration,
}

pub(super) enum Stop {
    Cancelled,
    Regressed,
    Expired,
}

impl Budget {
    pub(super) const fn elapsed(&self) -> Duration {
        self.last
    }

    pub(super) fn sample(
        &mut self,
        clock: &impl Fn() -> Result<Duration, Stop>,
    ) -> Result<Duration, Stop> {
        let elapsed = clock()?;
        check(self.last, elapsed)?;
        self.last = elapsed;
        Ok(elapsed)
    }
}

pub(super) fn check(last: Duration, elapsed: Duration) -> Result<(), Stop> {
    if elapsed < last {
        return Err(Stop::Regressed);
    }
    if elapsed >= DEADLINE {
        return Err(Stop::Expired);
    }
    Ok(())
}
