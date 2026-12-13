// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal reference shared by the manual worker integration tests.

use tallyline_reference_data::api::model::{CachedReference, EndpointData, Terminal, TerminalText};
use tallyline_shared_kernel::api::model::{TerminalId, Timestamp};

pub(super) fn reference() -> CachedReference {
    CachedReference::new(
        Timestamp::from_seconds(900),
        EndpointData::Terminals(vec![Terminal::new(
            TerminalId(11),
            TerminalText {
                name: "Depot".to_owned(),
                nickname: "DP".to_owned(),
                display_name: "Shop".to_owned(),
                location: "Pyro".to_owned(),
            },
            true,
        )]),
    )
}
