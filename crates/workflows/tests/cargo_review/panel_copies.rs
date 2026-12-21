// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Private evidence from source-scale corrections.

#[cfg(all(
    target_arch = "x86_64",
    any(
        all(target_os = "linux", target_env = "gnu"),
        all(target_os = "windows", target_env = "msvc")
    )
))]
#[path = "panel_capacity.rs"]
mod capacity;

use super::super::super::pyro_gateway::shop_ink;
use super::{fixture, queue, select};
use std::sync::Arc;
use tallyline_adapter_files::api::PanelCopies;
use tallyline_reporting::api::model::GroupingWindow;
use tallyline_workflows::api::PanelCopyStore;
use tallyline_workflows::api::model::{
    DraftEvidence, PanelCopyFailure, SelectedShop, ShopWorksheet,
};

fn corrected_sheet() -> Result<ShopWorksheet, String> {
    captured_sheet([1, 2], fixture::NOW)
}

fn captured_sheet(
    [bottom, top]: [u8; 2],
    at: tallyline_shared_kernel::api::model::Timestamp,
) -> Result<ShopWorksheet, String> {
    let mut queue = queue().map_err(|_| "queue fixture")?;
    for seed in [bottom, top] {
        queue.admit(super::image(seed, at));
    }
    queued_sheet(&mut queue, [bottom, top])
}

fn queued_sheet(
    queue: &mut tallyline_workflows::api::CaptureQueue,
    [bottom, top]: [u8; 2],
) -> Result<ShopWorksheet, String> {
    let snapshot = Arc::new(fixture::prices().map_err(|_| "price fixture")?);
    let (_, lower) = shop_ink::captured(bottom, (160, 282), "SHOP QUANTITY", &snapshot)?;
    let (_, upper) = shop_ink::captured(top, (38, 160), "IN STOCK x", &snapshot)?;
    let lower = super::select_queued(queue, bottom, &snapshot, Arc::new(lower))?;
    let upper = super::select_queued(queue, top, &snapshot, Arc::new(upper))?;
    SelectedShop::worksheet(&[&lower, &upper], GroupingWindow::default(), fixture::NOW)
        .ok_or_else(|| "no evidence".into())
}

fn evidence() -> Result<DraftEvidence, String> {
    corrected_sheet()?
        .draft_evidence()
        .ok_or_else(|| "missing evidence".into())
}

#[path = "panel_reserve.rs"]
mod panel_reserve;
#[path = "panel_sizes.rs"]
mod panel_sizes;
#[path = "stored_draft.rs"]
mod stored_draft;

#[test]
fn a_retry_completes_the_same_draft_only_after_every_page_is_available() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("panels");
    let draft = evidence().unwrap();
    let limit = std::cell::Cell::new(Some(1_000_000));
    let open = || {
        PanelCopies::new(path.clone(), 1024, |directory| {
            if directory == root.path() {
                Some(1024)
            } else {
                limit.take()
            }
        })
        .unwrap()
    };
    {
        let mut store = open();
        assert!(matches!(
            draft.stage(&mut store),
            Err(PanelCopyFailure::SpaceUnknown { write_bytes }) if write_bytes > 0
        ));
    }
    assert_eq!(path.read_dir().unwrap().count(), 1);
    limit.set(Some(1_000_000));
    let mut store = open();
    let staged = draft.stage(&mut store).unwrap();
    assert!(std::ptr::eq(staged.draft(), &draft));
    assert_eq!(staged.pages().len(), 2);
    assert_eq!(path.read_dir().unwrap().count(), 2);
    for ((page, digest), wanted) in staged.pages().zip(draft.pages()) {
        assert!(std::ptr::eq(page, wanted));
        let source = page.panels().source_geometry().unwrap();
        let pair = store
            .load_pair(page.source().capture(), digest, source)
            .unwrap();
        assert_eq!(&pair.shop, wanted.panels().shop().raster());
        assert_eq!(&pair.location, wanted.panels().location().raster());
    }
    assert!(draft.stage(&mut store).is_ok());
}

#[test]
fn reopening_a_private_pair_preserves_only_the_two_redacted_source_scale_rasters() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("panels");
    let draft = evidence().unwrap();
    let page = &draft.pages()[0];
    let source = page.panels().source_geometry().unwrap();
    let capture = page.source().capture();
    let mut store = PanelCopies::new(path.clone(), 1024, |_| Some(1_000_000)).unwrap();
    let digest = store.save_pair(page).unwrap();
    assert_eq!(store.save_pair(page), Ok(digest));

    let reopened = PanelCopies::new(path.clone(), 1024, |_| None).unwrap();
    let pair = reopened.load_pair(capture, digest, source).unwrap();
    assert_eq!(&pair.shop, page.panels().shop().raster());
    assert_eq!(&pair.location, page.panels().location().raster());
    assert_eq!((pair.shop.width(), pair.shop.height()), (550, 300));
    assert_eq!((pair.location.width(), pair.location.height()), (125, 25));
    assert!(!pair.shop.argb().contains(&0xffff_00ff));
    assert!(!pair.location.argb().contains(&0xffff_00ff));
    assert!(
        reopened
            .load_pair(fixture::capture(1), digest, source)
            .is_err()
    );
    let files: Vec<_> = path
        .read_dir()
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    let bytes = std::fs::read(&files[0]).unwrap();
    assert!(!bytes.windows(4).any(|color| color == [255, 255, 0, 255]));
}

#[test]
fn the_same_capture_and_file_cannot_reopen_under_a_different_correction() {
    use tallyline_workflows::api::model::ManualPanels;

    let root = tempfile::tempdir().unwrap();
    let mut store =
        PanelCopies::new(root.path().join("panels"), 1024, |_| Some(1_000_000)).unwrap();
    let draft = evidence().unwrap();
    let page = &draft.pages()[0];
    let digest = store.save_pair(page).unwrap();
    let capture = page.source().capture();
    let source = page.panels().source_geometry().unwrap();
    let shifted = source.location().map(|[x, y]| [x + 1, y]);
    let raster = shop_ink::source_raster((38, 160)).unwrap();
    for correction in [
        ManualPanels::new(source.shop(), shifted, source.header_bottom()),
        ManualPanels::new(source.shop(), source.location(), source.header_bottom() + 1),
    ] {
        let alternative = correction.preview(&raster).unwrap();
        let other = alternative.source_geometry().unwrap();
        assert!(matches!(
            store.load_pair(capture, digest, other),
            Err(PanelCopyFailure::MissingOrChanged)
        ));
    }
    assert!(store.load_pair(capture, digest, source).is_ok());
}

#[test]
fn the_probe_must_leave_the_reserve_after_the_complete_pair_and_header() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("panels");
    let draft = evidence().unwrap();
    let page = &draft.pages()[0];
    let source = page.panels().source_geometry().unwrap();
    const PAIR_BYTES: u64 = 88 + (550 * 300 + 125 * 25) * 4;
    const RESERVE: u64 = 1024;
    let capacity = std::cell::Cell::new(None);
    let mut store = PanelCopies::new(path.clone(), RESERVE, |directory| {
        if directory == root.path() {
            return Some(RESERVE);
        }
        assert_eq!(directory, path);
        capacity.get()
    })
    .unwrap();
    assert_eq!(
        store.save_pair(page),
        Err(PanelCopyFailure::SpaceUnknown {
            write_bytes: PAIR_BYTES
        })
    );
    for size in [0, RESERVE, PAIR_BYTES + RESERVE - 1] {
        capacity.set(Some(size));
        assert_eq!(
            store.save_pair(page),
            Err(PanelCopyFailure::LowSpace {
                write_bytes: PAIR_BYTES
            })
        );
        assert_eq!(path.read_dir().unwrap().count(), 0);
    }
    capacity.set(Some(PAIR_BYTES + RESERVE));
    let digest = store.save_pair(page).unwrap();
    capacity.set(None);
    assert_eq!(store.save_pair(page), Ok(digest));
    assert_eq!(
        store.save_pair(&draft.pages()[1]),
        Err(PanelCopyFailure::SpaceUnknown {
            write_bytes: PAIR_BYTES
        })
    );
    assert_eq!(path.read_dir().unwrap().count(), 1);
    assert!(
        store
            .load_pair(page.source().capture(), digest, source)
            .is_ok()
    );
}

#[test]
fn corrupted_or_replaced_pairs_are_never_returned_or_repaired_by_retry() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("panels");
    let draft = evidence().unwrap();
    let page = &draft.pages()[0];
    let source = page.panels().source_geometry().unwrap();
    let mut store = PanelCopies::new(path.clone(), 1024, |_| Some(1_000_000)).unwrap();
    let digest = store.save_pair(page).unwrap();
    let file = path.read_dir().unwrap().next().unwrap().unwrap().path();
    let data = std::fs::read(&file).unwrap();
    let other = store.save_pair(&draft.pages()[1]).unwrap();
    let second = path
        .read_dir()
        .unwrap()
        .map(|file| file.unwrap().path())
        .find(|p| p != &file)
        .unwrap();
    let mut changed = data.clone();
    *changed.last_mut().unwrap() ^= 1;
    let mut longer = data.clone();
    longer.push(0);
    for bytes in [
        changed,
        longer,
        data[1..].to_vec(),
        std::fs::read(second).unwrap(),
    ] {
        std::fs::write(&file, &bytes).unwrap();
        assert_eq!(
            store.load_pair(page.source().capture(), digest, source),
            Err(PanelCopyFailure::MissingOrChanged)
        );
        assert_eq!(
            store.save_pair(page),
            Err(PanelCopyFailure::MissingOrChanged)
        );
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
    }
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        store.load_pair(page.source().capture(), digest, source),
        Err(PanelCopyFailure::MissingOrChanged)
    );
    assert!(
        store
            .load_pair(
                draft.pages()[1].source().capture(),
                other,
                draft.pages()[1].panels().source_geometry().unwrap()
            )
            .is_ok()
    );
}

#[test]
fn the_copy_root_cannot_traverse_an_unchecked_parent() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    std::fs::create_dir(&data).unwrap();
    let escaped = data.join("..").join("panels");
    assert!(matches!(
        PanelCopies::new(escaped, 1024, |_| None),
        Err(PanelCopyFailure::Unavailable)
    ));
    assert!(!root.path().join("panels").exists());
}

#[cfg(unix)]
#[test]
fn a_linked_ancestor_cannot_redirect_a_new_or_reopened_pair() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    let other = root.path().join("other");
    std::fs::create_dir(&data).unwrap();
    let mut store = PanelCopies::new(data.join("panels"), 1024, |_| Some(1_000_000)).unwrap();
    let draft = evidence().unwrap();
    let page = &draft.pages()[0];
    let source = page.panels().source_geometry().unwrap();
    let digest = store.save_pair(page).unwrap();
    std::fs::rename(&data, &other).unwrap();
    std::os::unix::fs::symlink(&other, &data).unwrap();
    assert!(PanelCopies::new(data.join("more"), 1024, |_| None).is_err());
    assert!(!other.join("more").exists());
    assert_eq!(
        store.load_pair(page.source().capture(), digest, source),
        Err(PanelCopyFailure::Unavailable)
    );
    assert_eq!(store.save_pair(page), Err(PanelCopyFailure::Unavailable));
}

#[test]
fn failed_publication_leaves_no_new_pending_pair_and_keeps_unrelated_files() {
    let root = tempfile::tempdir().unwrap();
    let draft = evidence().unwrap();
    let page = &draft.pages()[0];
    let path = root.path().join("panels");
    let mut store = PanelCopies::new(path.clone(), 1024, |_| Some(1_000_000)).unwrap();
    store.save_pair(page).unwrap();
    let file = path.read_dir().unwrap().next().unwrap().unwrap().path();
    std::fs::remove_file(&file).unwrap();
    let occupied = file.with_extension(format!("{}-0.pending", std::process::id()));
    std::fs::write(&occupied, b"existing").unwrap();
    let mut blocked = PanelCopies::new(path.clone(), 1024, |_| {
        std::fs::create_dir(&file).unwrap();
        Some(1_000_000)
    })
    .unwrap();
    assert_eq!(blocked.save_pair(page), Err(PanelCopyFailure::Unavailable));
    assert!(file.is_dir());
    assert_eq!(std::fs::read(occupied).unwrap(), b"existing");
    assert_eq!(path.read_dir().unwrap().count(), 2);
}

#[test]
fn a_freely_sized_preview_cannot_replace_the_verified_source_scale() {
    use super::super::super::pyro_gateway::{WrappedNames, public_shop};
    use tallyline_workflows::api::model::{ShopChoice, ShopPreview};
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("panels");
    let mut store = PanelCopies::new(path.clone(), 1024, |_| Some(10_000_000)).unwrap();
    let snapshot = Arc::new(fixture::prices().unwrap());
    let mut queue = queue().unwrap();
    let preview = Arc::new(
        ShopPreview::read_capture(
            fixture::capture(1),
            Arc::new(public_shop().unwrap()),
            &snapshot,
            &mut WrappedNames,
        )
        .unwrap(),
    );
    let first = select(&mut queue, 1, &snapshot, Arc::clone(&preview))
        .unwrap()
        .with_choices(
            &preview,
            [ShopChoice::Excluded, ShopChoice::Selected(fixture::IRON)].into(),
        )
        .unwrap();
    let sheet =
        SelectedShop::worksheet(&[&first], GroupingWindow::default(), fixture::NOW).unwrap();
    let draft = sheet.draft_evidence().unwrap();
    assert_eq!(
        store.save_pair(&draft.pages()[0]),
        Err(PanelCopyFailure::UnverifiedScale)
    );
    assert!(matches!(
        draft.stage(&mut store),
        Err(PanelCopyFailure::UnverifiedScale)
    ));
    assert_eq!(path.read_dir().unwrap().count(), 0);
}
