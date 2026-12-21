// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder proposals and explicit registration.

use std::ffi::OsStr;
use std::slice;
use tallyline_capture::api::model::{
    CaptureFolders, CatchUp, EnvironmentChoice, FolderChangeError, FolderDepth, FolderSelection,
    ImportCutoff, ImportMode, WatchMethod, WatchedFolder,
};
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{FolderLocation, Timestamp};

struct At(u64);

impl Clock for At {
    fn now(&self) -> Timestamp {
        Timestamp::from_seconds(self.0)
    }
}

#[test]
fn a_new_folder_starts_with_a_fixed_day_manual_import_and_automatic_environment() {
    let path = "private-user/screenshots";
    let location =
        FolderLocation::from_resolved(path.into(), path.into()).expect("non-empty folder");
    let folder = WatchedFolder::propose(location.clone(), &At(86_500)).expect("valid cutoff");
    assert_eq!(folder.location().as_os_str(), OsStr::new(path));
    assert!(!format!("{folder:?}").contains("private-user"));
    assert_eq!(folder.mode(), ImportMode::Manual);
    assert!(folder.enabled());
    assert_eq!(folder.environment(), EnvironmentChoice::Automatic);
    assert_eq!(folder.selection().depth(), FolderDepth::Direct);
    assert_eq!(
        folder.selection().extensions(),
        ["bmp", "jpeg", "jpg", "png"]
    );
    assert_eq!(
        folder.cutoff().lower_bound(),
        Some(Timestamp::from_seconds(100))
    );
    assert!(WatchedFolder::propose(location, &At(86_399)).is_none());
}

#[test]
fn empty_or_nul_locations_cannot_be_proposed() {
    for invalid in ["", "a\0b"] {
        assert!(FolderLocation::from_resolved(invalid.into(), "root".into()).is_none());
        assert!(FolderLocation::from_resolved("selected".into(), invalid.into()).is_none());
    }
}

#[test]
fn explicit_confirmation_preserves_distinct_paths_and_never_silently_resets_the_cutoff() {
    let a = FolderLocation::from_resolved("one".into(), "one".into()).expect("first name");
    let b = FolderLocation::from_resolved("two".into(), "two".into()).expect("second name");
    let first = WatchedFolder::propose(a.clone(), &At(86_500)).expect("first folder");
    let second = WatchedFolder::propose(b, &At(86_600)).expect("second folder");
    let repeated = WatchedFolder::propose(a, &At(86_700)).expect("same name");
    let initial = CaptureFolders::default();
    let both = initial
        .confirm(first.clone())
        .expect("first")
        .confirm(second.clone())
        .expect("second");
    assert!(initial.folders().is_empty());
    assert_eq!(both.confirm(repeated), Err(FolderChangeError::Duplicate));
    assert_eq!(both.folders(), &[first.clone(), second.clone()]);
    assert_eq!(both.active().count(), 2);

    let disabled = first.clone().disable();
    let one_active = both.revise(&first, disabled.clone()).expect("disable");
    assert_eq!(one_active.folders().len(), 2);
    assert_eq!(one_active.active().collect::<Vec<_>>(), [&second]);
    assert_eq!(
        one_active.revise(&disabled, disabled.clone().enable()),
        Ok(both.clone())
    );
    let remaining = one_active.remove(&disabled).expect("remove");
    assert_eq!(remaining.folders(), slice::from_ref(&second));
    assert_eq!(
        remaining.revise(&disabled, first),
        Err(FolderChangeError::Missing)
    );
    assert_eq!(remaining.remove(&disabled), Err(FolderChangeError::Missing));
    assert!(
        remaining
            .remove(&second)
            .expect("last")
            .folders()
            .is_empty()
    );
}

#[test]
fn an_explicit_edit_preserves_the_cutoff_and_other_folders() {
    let a = FolderLocation::from_resolved("one".into(), "one".into()).expect("first name");
    let b = FolderLocation::from_resolved("two".into(), "two".into()).expect("second name");
    let first = WatchedFolder::propose(a, &At(86_500)).expect("first");
    let second = WatchedFolder::propose(b, &At(86_600)).expect("second");
    let both = CaptureFolders::default()
        .confirm(first.clone())
        .expect("first")
        .confirm(second.clone())
        .expect("second");
    let selection =
        FolderSelection::with_extensions(FolderDepth::Recursive, &["png", "JPG", "jpg"])
            .expect("custom suffixes");
    let automatic = ImportMode::Automatic {
        method: WatchMethod::Polling,
        catch_up: CatchUp::Disabled,
    };
    let edited = first
        .clone()
        .with_mode(automatic)
        .with_environment(EnvironmentChoice::Fixed(GameEnvironment::Ptu))
        .with_selection(selection);
    let revised = both.revise(&first, edited.clone()).expect("updated");
    let [changed, untouched] = revised.folders() else {
        panic!("both retained");
    };
    assert_eq!(untouched, &second);
    assert_eq!(changed.cutoff(), first.cutoff());
    assert_eq!(changed.mode(), automatic);
    assert_eq!(changed.selection().depth(), FolderDepth::Recursive);
    assert_eq!(changed.selection().extensions(), ["jpg", "png"]);
    assert_eq!(
        changed.environment(),
        EnvironmentChoice::Fixed(GameEnvironment::Ptu)
    );
    assert_eq!(revised.active().count(), 2);

    let manual = edited
        .with_environment(EnvironmentChoice::AskEveryImage)
        .with_cutoff(ImportCutoff::include_older())
        .with_mode(ImportMode::Manual);
    assert_eq!(manual.environment(), EnvironmentChoice::AskEveryImage);
    assert_eq!(manual.mode(), ImportMode::Manual);
    assert_eq!(manual.cutoff().lower_bound(), None);
    assert_eq!(
        changed.cutoff(),
        ImportCutoff::newer_than(Timestamp::from_seconds(100))
    );
}

#[test]
fn revising_and_removing_a_folder_require_the_original_resolved_location() {
    let path = FolderLocation::from_resolved("selected".into(), "first".into()).expect("original");
    let other =
        FolderLocation::from_resolved("selected".into(), "second".into()).expect("redirect");
    let original = WatchedFolder::propose(path, &At(86_500)).expect("original folder");
    let changed = WatchedFolder::propose(other, &At(86_500)).expect("redirect");
    let registered = CaptureFolders::default()
        .confirm(original.clone())
        .expect("confirmation");
    assert_eq!(
        registered.confirm(changed.clone()),
        Err(FolderChangeError::Duplicate)
    );
    assert_eq!(
        registered.revise(&changed, changed.clone()),
        Err(FolderChangeError::Missing)
    );
    assert_eq!(registered.remove(&changed), Err(FolderChangeError::Missing));
    assert_eq!(
        registered.revise(&original, changed),
        Err(FolderChangeError::ChangedLocation)
    );
}

#[test]
fn an_edit_based_on_an_old_selection_cannot_reactivate_or_remove_a_disabled_folder() {
    let path = FolderLocation::from_resolved("folder".into(), "folder".into()).expect("location");
    let original = WatchedFolder::propose(path, &At(86_500)).expect("original");
    let registered = CaptureFolders::default()
        .confirm(original.clone())
        .expect("confirmed");
    let stale = original.clone().with_cutoff(ImportCutoff::include_older());
    let disabled = registered
        .revise(&original, original.clone().disable())
        .expect("disabled");
    assert_eq!(
        disabled.revise(&original, stale),
        Err(FolderChangeError::Stale)
    );
    assert_eq!(disabled.remove(&original), Err(FolderChangeError::Stale));
    assert_eq!(disabled.active().count(), 0);
}
