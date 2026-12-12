// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Draft recency for manual terminal and environment selection.

use std::error::Error;
use tallyline_game::api::model::GameEnvironment;
use tallyline_reporting::api::model::ReportKey;
use tallyline_reporting::api::{ReportRepository, RepositoryError};
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp, TradeSide};

pub(super) fn committed_recency(store: &mut impl ReportRepository) -> Result<(), Box<dyn Error>> {
    let live = ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live)?;
    let ptu = ReportKey::new(TerminalId(12), TradeSide::Buy, GameEnvironment::Ptu)?;
    let observed = Timestamp::from_seconds(1_000);
    let mut first = store.create_manual(live, observed, None)?;
    let mut stale = store.load_draft(first.id())?.ok_or("missing first Draft")?;
    let original = first.version();
    first.add_commodity(CommodityId(42))?;
    store.save_draft(&first, original)?;
    let second = store.create_manual(ptu, observed, None)?;
    assert_eq!(store.drafts()?.first(), Some(&second), "latest creation");

    stale.add_commodity(CommodityId(43))?;
    assert_eq!(
        store.save_draft(&stale, original),
        Err(RepositoryError::Conflict)
    );
    assert_eq!(store.drafts()?.first(), Some(&second), "after a conflict");
    assert_eq!(store.load_draft(first.id())?.as_ref(), Some(&first));

    let current = first.version();
    first.add_commodity(CommodityId(43))?;
    store.save_draft(&first, current)?;
    assert_eq!(store.drafts()?, [first, second], "after a successful edit");
    Ok(())
}
