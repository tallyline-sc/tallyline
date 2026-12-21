// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Version observations bound to capture identity across a patch.

use super::super::super::pyro_gateway::shop_ink;
use super::{fixture, image, queue, select};
use std::sync::Arc;
use tallyline_capture::api::model::{FolderEvidence, ImportedCapture};
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{
    EnvironmentMapping, GameEnvironment, GameVersion, VersionAtCapture,
};
use tallyline_reporting::api::model::GroupingWindow;
use tallyline_shared_kernel::api::model::{Timestamp, UexEnvironment};
use tallyline_workflows::api::model::{DraftEvidence, GroupVersion, SelectedShop};

const LATER: Timestamp = Timestamp::from_seconds(1_120);

fn after_patch() -> Result<DraftEvidence, String> {
    let snapshot = Arc::new(fixture::prices().map_err(|_| "price fixture")?);
    let mut queue = queue().map_err(|_| "queue fixture")?;
    let mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Ptu, UexEnvironment::Live);
    let mut at = |seed, time, interval, title| {
        queue.admit(ImportedCapture::from_folder(
            image(seed, time).origin(),
            FolderEvidence {
                from_path: Some(GameEnvironment::Ptu),
                ..FolderEvidence::default()
            },
            &mapping,
        ));
        let (_, preview) = shop_ink::captured(seed, interval, title, &snapshot)?;
        select(&mut queue, seed, &snapshot, preview)
    };
    let top = at(1, LATER, (38, 160), "IN STOCK x")?;
    let bottom = at(2, fixture::NOW, (160, 282), "SHOP QUANTITY")?;
    SelectedShop::worksheet(&[&top, &bottom], GroupingWindow::default(), LATER)
        .and_then(|sheet| sheet.draft_evidence())
        .ok_or_else(|| "no evidence".into())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags contain a double underscore."
)]
fn r_cap_3b_q_ocr__a_draft_dates_each_capture_in_its_frozen_target() -> Result<(), String> {
    let draft = after_patch()?;
    assert_eq!(draft.key().environment(), GameEnvironment::Ptu);
    assert_eq!(
        draft.review().pages(),
        &[fixture::capture(1), fixture::capture(2)]
    );
    let mut history = GameVersionHistory::default();
    assert!(draft.scan_versions(&history).is_none());
    history.observe(fixture::NOW, "4.9", Some("test")).unwrap();
    history.observe(LATER, "4.10", Some("test")).unwrap();
    let versions = draft.scan_versions(&history).ok_or("no history")?;
    assert_eq!(versions.environment(), UexEnvironment::Live);
    assert_eq!(versions.assessment(), GroupVersion::Uncertain);
    let [old, new] = versions.sources() else {
        return Err("two captures".into());
    };
    for (entry, id, label) in [(old, 2, "4.9"), (new, 1, "4.10")] {
        assert_eq!(entry.capture(), fixture::capture(id));
        assert_eq!(
            entry.version(),
            VersionAtCapture::Certain(GameVersion::new(label).unwrap())
        );
    }
    Ok(())
}
