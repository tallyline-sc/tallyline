// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Worker-local available space for new private pairs.

use super::evidence;
use tallyline_adapter_files::api::PanelCopies;
use tallyline_workflows::api::PanelCopyStore;
use tallyline_workflows::api::model::PanelCopyFailure;

#[test]
fn the_worker_checks_local_capacity_before_publishing_a_new_pair() {
    use tallyline_adapter_platform::api::available_local_bytes;
    std::thread::spawn(|| {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("evidence");
        let draft = evidence().unwrap();
        let page = &draft.pages()[0];
        let blocked = PanelCopies::new(data.clone(), u64::MAX, available_local_bytes);
        assert_eq!(blocked.err(), Some(PanelCopyFailure::LowSpace { write_bytes: 0 }));
        assert!(!data.try_exists().unwrap());
        let mut allowed = PanelCopies::new(data.clone(), 0, available_local_bytes).unwrap();
        let mut blocked = PanelCopies::new(data.clone(), u64::MAX, available_local_bytes).unwrap();
        assert!(matches!(blocked.save_pair(page), Err(PanelCopyFailure::LowSpace { write_bytes }) if write_bytes > 0));
        assert_eq!(data.read_dir().unwrap().count(), 0);

        let digest = allowed.save_pair(page).unwrap();
        let source = page.panels().source_geometry().unwrap();
        let pair = allowed
            .load_pair(page.source().capture(), digest, source)
            .unwrap();
        assert_eq!(&pair.shop, page.panels().shop().raster());
        let file = data.read_dir().unwrap().next().unwrap().unwrap().path();
        assert!(available_local_bytes(&file).is_none());
        assert!(available_local_bytes(&data.join("missing")).is_none());
        assert!(available_local_bytes(&data.join("..")).is_none());
        assert!(available_local_bytes(std::path::Path::new(".")).is_none());
        assert!(available_local_bytes(&data.join("\0")).is_none());
    })
    .join()
    .unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn a_linked_ancestor_is_not_a_capacity_source() {
    use tallyline_adapter_platform::api::available_local_bytes;
    std::thread::spawn(|| {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let link = root.path().join("link");
        std::fs::create_dir_all(data.join("panels")).unwrap();
        std::os::unix::fs::symlink(&data, &link).unwrap();
        assert!(available_local_bytes(&data.join("panels")).is_some());
        assert!(available_local_bytes(&link.join("panels")).is_none());
    })
    .join()
    .unwrap();
}
