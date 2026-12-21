// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder estimates use time evidence only.

use std::fs::{self, File};
use std::io;
use std::time::{Duration, SystemTime};

use tallyline_adapter_files::api::model::{FolderDepth, FolderScanIssue, FolderSelection};
use tallyline_adapter_files::api::{self, FolderScanner};
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureFolders, CaptureTimeSettings, FolderChangeError, ImportCutoff, LocalResolution,
    WatchedFolder,
};
use tallyline_game::api::model::{CaptureInstant, GameEnvironment};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{CivilTime, Timestamp};

use super::directory;

struct Zone;

impl LocalTimeZone for Zone {
    fn resolve(&self, local: CivilTime) -> LocalResolution {
        assert_eq!(Some(local), CivilTime::new(2026, 1, 1, 0, 0, 0));
        LocalResolution::Unique(Timestamp::from_seconds(1_767_225_600))
    }
}

#[test]
fn the_preview_counts_the_copied_screenshot_by_name_without_decoding() -> io::Result<()> {
    let root = directory::directory("preview")?;
    fs::create_dir(root.join("nested"))?;
    let boundary = 1_767_225_610;
    for (name, seconds) in [
        (
            "nested/ScreenShot-2026-01-01_00-00-00-ABC.jpg",
            boundary + 20,
        ),
        ("exact.png", boundary),
        ("after.jpg", boundary + 1),
        ("ignored.txt", boundary - 50),
    ] {
        File::create_new(root.join(name))?
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))?;
    }
    let selection = FolderSelection::new(FolderDepth::Recursive);
    let mut preview = ImportCutoff::newer_than(Timestamp::from_seconds(boundary)).preview();
    let scan = FolderScanner::start(&root, &selection).map_err(io::Error::other)?;
    for item in scan.import_times(CaptureTimeSettings::default(), &Zone) {
        let time = item.map_err(io::Error::other)?;
        preview = preview.observe(time);
    }
    directory::remove_directory(root)?;
    assert_eq!(preview.eligible(), 1);
    assert_eq!(preview.skipped(), 2);
    let oldest = preview
        .oldest_skipped()
        .ok_or_else(|| io::Error::other("missing oldest"))?;
    assert_eq!(
        oldest,
        CaptureInstant::Certain(Timestamp::from_seconds(1_767_225_600))
    );
    Ok(())
}

#[test]
fn an_unusable_date_is_reported_separately_and_other_candidates_survive() -> io::Result<()> {
    let root = directory::directory("preview-issue")?;
    let before_epoch = SystemTime::UNIX_EPOCH - Duration::from_secs(5);
    File::create_new(root.join("invalid.png"))?.set_modified(before_epoch)?;
    for name in ["one.jpg", "two.png"] {
        File::create_new(root.join(name))?.set_modified(SystemTime::UNIX_EPOCH)?;
    }
    let selection = FolderSelection::new(FolderDepth::Direct);
    let mut preview = ImportCutoff::include_older().preview();
    let mut issues = Vec::new();
    let scan = FolderScanner::start(&root, &selection).map_err(io::Error::other)?;
    for item in scan.import_times(CaptureTimeSettings::default(), &Zone) {
        match item {
            Ok(time) => preview = preview.observe(time),
            Err(issue) => issues.push(issue),
        }
    }
    directory::remove_directory(root)?;
    assert_eq!(issues, [FolderScanIssue::InvalidTime]);
    assert_eq!(preview.eligible(), 2);
    assert_eq!(preview.skipped(), 0);
    assert_eq!(preview.oldest_skipped(), None);
    Ok(())
}

struct At(Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

#[test]
fn a_configured_proposal_applies_the_same_filter_and_cutoff_across_previews() -> io::Result<()> {
    let area = directory::directory("proposal")?;
    let root = area.join("StarCitizen/PTU/screenshots");
    fs::create_dir_all(root.join("nested"))?;
    let boundary = 1_767_225_610;
    for (name, seconds) in [
        ("nested/copied.custom", boundary - 1),
        ("ignored.jpg", boundary - 2),
        ("kept.heic", boundary + 1),
        ("private.custom", boundary + 2),
    ] {
        File::create_new(root.join(name))?
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))?;
    }
    let location = api::resolve_folder_location(&root).map_err(io::Error::other)?;
    let selection = FolderSelection::with_extensions(FolderDepth::Recursive, &["custom"])
        .map_err(io::Error::other)?;
    let folder = WatchedFolder::propose(location, &At(Timestamp::from_seconds(boundary + 86_400)))
        .expect("valid cutoff")
        .with_selection(selection);
    let inspect = |proposal: &WatchedFolder| {
        api::preview_folder(proposal, CaptureTimeSettings::default(), &Zone, || false)
            .map_err(io::Error::other)
    };
    let before = inspect(&folder)?;
    let all = inspect(&folder.with_cutoff(ImportCutoff::include_older()))?;
    directory::remove_directory(area)?;
    assert_eq!(before.counts.eligible(), 2);
    assert_eq!(before.counts.skipped(), 1);
    assert_eq!(
        before.counts.oldest_skipped(),
        Some(CaptureInstant::Uncertain(Timestamp::from_seconds(
            boundary - 1
        )))
    );
    assert_eq!(before.channel, Some(GameEnvironment::Ptu));
    assert_eq!(before.issues, Default::default());
    assert_eq!(all.counts.eligible(), 3);
    assert_eq!(all.counts.skipped(), 0);
    assert!(!format!("{before:?}").contains("private.custom"));
    Ok(())
}

#[test]
fn cancellation_stops_even_a_walk_of_unrelated_files_without_returning_a_partial_count()
-> io::Result<()> {
    let area = directory::directory("cancelled-preview")?;
    for index in 0..10 {
        File::create_new(area.join(format!("{index}.txt")))?;
    }
    let location = api::resolve_folder_location(&area).map_err(io::Error::other)?;
    let folder = WatchedFolder::propose(location, &At(Timestamp::from_seconds(86_400)))
        .expect("valid cutoff");
    let mut polls = 0;
    let result = api::preview_folder(&folder, CaptureTimeSettings::default(), &Zone, || {
        polls += 1;
        polls >= 4
    });
    directory::remove_directory(area)?;
    assert_eq!(result, Err(FolderScanIssue::Cancelled));
    assert_eq!(polls, 4);
    let stopped = api::preview_folder(&folder, CaptureTimeSettings::default(), &Zone, || true);
    assert_eq!(stopped, Err(FolderScanIssue::Cancelled));
    let missing = api::preview_folder(&folder, CaptureTimeSettings::default(), &Zone, || false);
    assert_eq!(
        missing,
        Err(FolderScanIssue::Unavailable(io::ErrorKind::NotFound))
    );
    Ok(())
}

#[test]
fn the_selected_root_keeps_its_channel_and_bad_entries_are_counted_separately() -> io::Result<()> {
    let area = directory::directory("preview-issues")?;
    let actual = area.join("elsewhere");
    fs::create_dir(&actual)?;
    fs::create_dir_all(area.join("StarCitizen/LIVE"))?;
    super::link_directory(&area, "elsewhere", "StarCitizen/LIVE/screenshots")?;
    super::link_directory(&area, "StarCitizen", "elsewhere/loop")?;
    File::create_new(actual.join("time.png"))?
        .set_modified(SystemTime::UNIX_EPOCH - Duration::from_secs(5))?;
    File::create_new(actual.join("allowed.bmp"))?;
    let location = api::resolve_folder_location(&area.join("StarCitizen/LIVE/screenshots"))
        .map_err(io::Error::other)?;
    let folder = WatchedFolder::propose(location, &At(Timestamp::from_seconds(86_400)))
        .expect("valid cutoff")
        .with_selection(FolderSelection::new(FolderDepth::Recursive));
    let result = api::preview_folder(&folder, CaptureTimeSettings::default(), &Zone, || false);
    directory::remove_directory(area)?;
    let preview = result.map_err(io::Error::other)?;
    assert_eq!(preview.channel, Some(GameEnvironment::Live));
    assert_eq!(preview.counts.eligible(), 1);
    assert_eq!(preview.counts.skipped(), 0);
    assert_eq!(preview.issues.links, 1);
    assert_eq!(preview.issues.invalid_times, 1);
    assert_eq!(preview.issues.unavailable, 0);
    assert_eq!(preview.issues.changed, 0);
    Ok(())
}

#[test]
fn the_same_directory_cannot_be_confirmed_through_an_alias_or_trailing_separator() -> io::Result<()>
{
    let area = directory::directory("duplicates")?;
    let root = area.join("screenshots");
    fs::create_dir(&root)?;
    super::link_directory(&area, "screenshots", "alias")?;
    let clock = At(Timestamp::from_seconds(86_500));
    let selected = api::resolve_folder_location(&root).map_err(io::Error::other)?;
    let first = WatchedFolder::propose(selected, &clock).expect("valid cutoff");
    let registered = CaptureFolders::default()
        .confirm(first)
        .expect("first selection");
    for path in [root.join(""), area.join("alias")] {
        let location = api::resolve_folder_location(&path).map_err(io::Error::other)?;
        assert_eq!(location.as_os_str(), path.as_os_str());
        let duplicate = WatchedFolder::propose(location, &clock).expect("valid cutoff");
        assert_eq!(
            registered.confirm(duplicate),
            Err(FolderChangeError::Duplicate)
        );
    }
    directory::remove_directory(area)
}

#[test]
fn a_redirected_root_does_not_change_the_preview_source() -> io::Result<()> {
    let area = directory::directory("changed-root")?;
    for name in ["original", "other"] {
        fs::create_dir(area.join(name))?;
    }
    File::create_new(area.join("other/unexpected.png"))?;
    super::link_directory(&area, "original", "selected")?;
    let path = area.join("selected");
    let location = api::resolve_folder_location(&path).map_err(io::Error::other)?;
    let folder = WatchedFolder::propose(location, &At(Timestamp::from_seconds(86_400)))
        .expect("valid cutoff");
    let redirect = || {
        #[cfg(windows)]
        fs::remove_dir(&path)?;
        #[cfg(unix)]
        fs::remove_file(&path)?;
        super::link_directory(&area, "other", "selected")
    };
    let mut polls = 0;
    let mut redirected = None;
    let during = api::preview_folder(&folder, CaptureTimeSettings::default(), &Zone, || {
        polls += 1;
        if polls == 2 {
            redirected = Some(redirect());
        }
        false
    });
    let after = api::preview_folder(&folder, CaptureTimeSettings::default(), &Zone, || false);
    directory::remove_directory(area)?;
    redirected.expect("redirected while scanning")?;
    assert_eq!(after, Err(FolderScanIssue::ChangedLocation));
    assert_eq!(during, Err(FolderScanIssue::ChangedLocation));
    Ok(())
}

#[cfg(windows)]
#[test]
fn handle_binding_allows_the_selected_junction_but_rejects_a_redirect_below_it() -> io::Result<()> {
    use std::path::Path;
    let area = directory::directory("bound-root")?;
    for name in ["original", "other"] {
        fs::create_dir(area.join(name))?;
        File::create_new(area.join(name).join("image.png"))?;
    }
    super::link_directory(&area, "original", "selected")?;
    super::link_directory(&area, "other", "original/escape")?;
    let path = area.join("selected");
    let location = api::resolve_folder_location(&path).map_err(io::Error::other)?;
    let folder = WatchedFolder::propose(location, &At(Timestamp::from_seconds(86_400)))
        .expect("valid cutoff")
        .with_selection(FolderSelection::new(FolderDepth::Recursive));
    let mut source = api::WindowsFolderSource::default();
    let name = Path::new("image.png");
    source.bind(&folder, name).map_err(io::Error::other)?;
    assert!(matches!(
        source.bind(&folder, Path::new(r"escape\image.png")),
        Err(FolderScanIssue::LinkSkipped)
    ));
    fs::remove_dir(&path)?;
    super::link_directory(&area, "other", "selected")?;
    assert!(matches!(
        source.bind(&folder, name),
        Err(FolderScanIssue::ChangedLocation)
    ));
    directory::remove_directory(area)
}
