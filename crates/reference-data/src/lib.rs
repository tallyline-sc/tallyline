// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cached reference vocabulary, endpoint freshness and refresh application services.

#![forbid(unsafe_code)]

pub mod api;
mod averages;
mod commodity_names;
mod connection;
mod local_priors;
mod name_comparison;
mod name_score;
mod name_tokens;
mod parameters;
mod price_band;
mod prior_history;
mod priors;
mod scu_tolerance;
mod snapshot;
mod terminal;
mod terminal_names;
mod tolerance;
