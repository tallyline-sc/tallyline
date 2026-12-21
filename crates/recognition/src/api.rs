// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public parsing, supplied-panel and local metadata ownership interfaces.

pub mod model;

pub use crate::anchor_labels::{TextDetector, find_text_anchors};
pub use crate::card_borders::measure_card_borders;
pub use crate::card_layout::assess_layout;
pub use crate::cargo_assessment::CargoCheck;
pub use crate::clipboard_screening::screen_clipboard_image;
pub use crate::commodity_name::CommodityResolver;
pub use crate::commodity_rows::StitchingService;
pub use crate::metadata_ownership_session::MetadataOwnershipSession;
pub use crate::numeric_reading::{parse_price_text, parse_quantity_text};
pub use crate::panel_preparation::prepare_panels;
pub use crate::panel_proposal::locate_for_review;
pub use crate::price_repair::PriceCandidateEvaluator;
pub use crate::price_token::parse_price_token;
pub use crate::profile_match::match_terminal_profiles;
pub use crate::quantity_token::parse_quantity_token;
pub use crate::scroll_coverage::order_captures;
pub use crate::section_coverage::stitch_sections;
pub use crate::shop_frame::{find_shop_frame, find_terminal_frames};
pub use crate::shop_preview::{preview_shop, read_shop_preview};
pub use crate::shop_sections::ShopDetector;
pub use crate::stitching::stitch_field;
pub use crate::terminal_resolver::TerminalResolver;
pub use crate::text_height::location_text_size;
pub use crate::tone_evidence::measure_tone;
