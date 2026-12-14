// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only account evidence and explicit recovery of a refused withdrawal.

use tallyline_shared_kernel::api::model::{ReleaseVersion, Timestamp};

/// A completed key-only check bound to one removal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WithdrawalAccountCheck {
    /// UEX confirmed the original account.
    Verified(Timestamp),
    /// The account needs fresh validation.
    Rejected(Timestamp),
    /// A temporary failure needs a later key-only read.
    Unavailable(Timestamp),
}

impl WithdrawalAccountCheck {
    /// Returns when the controller observed the reply.
    #[must_use]
    pub const fn checked_at(self) -> Timestamp {
        match self {
            Self::Verified(at) | Self::Rejected(at) | Self::Unavailable(at) => at,
        }
    }
}

/// Explicit action that lifted one removal hold without dispatching a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WithdrawalAcknowledgement {
    /// The user chose to resume after a token, endpoint or verified key refusal.
    Confirmed,
    /// A strictly newer stable client was verified at the user's request.
    Updated(ReleaseVersion),
    /// The original account passed validation after the key rejection.
    Revalidated(Timestamp),
}

/// One change to a specific removal hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WithdrawalRecovery {
    /// Retain the checked key result without lifting the hold.
    Check(WithdrawalAccountCheck),
    /// Resume the queue after explicit review.
    Acknowledge(WithdrawalAcknowledgement),
}
