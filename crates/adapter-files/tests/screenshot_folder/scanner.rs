// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Candidate discovery inside synthetic screenshot folders.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use tallyline_adapter_files::api::FolderScanner;
use tallyline_adapter_files::api::model::{FolderDepth, FolderScanIssue, FolderSelection};

use super::directory;

fn candidates(root: &Path, selection: &FolderSelection) -> io::Result<Vec<PathBuf>> {
    let mut found = FolderScanner::start(root, selection)
        .map_err(io::Error::other)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(io::Error::other)?;
    found.sort();
    Ok(found)
}

#[test]
fn the_default_filter_lists_regular_images_and_all_hdr_containers() -> io::Result<()> {
    let root = directory::directory("flat-scan")?;
    let images = [
        "a.JpG", "b.pNg", "c.bmp", "d.jpeg", "e.JXR", "f.avif", "g.exr", "h.heic", "i.heif",
    ];
    for name in images
        .into_iter()
        .chain(["j.jpg.bak", "k", "l.txt", "m.jpgx"])
    {
        fs::write(root.join(name), [])?;
    }
    fs::create_dir(root.join("sub.png"))?;
    fs::write(root.join("sub.png/nested.png"), [])?;
    let selection = FolderSelection::new(FolderDepth::Direct);
    let found = candidates(&root, &selection)?;
    assert_eq!(found, images.map(PathBuf::from));
    directory::remove_directory(root)
}

#[test]
fn recursive_scans_return_relative_names_in_separate_branches() -> io::Result<()> {
    let root = directory::directory("deep-scan")?;
    let images = ["a/nested/one.png", "b/two.jpg", "three.bmp"];
    for name in images {
        let path = root.join(name);
        fs::create_dir_all(
            path.parent()
                .ok_or_else(|| io::Error::other("missing parent"))?,
        )?;
        fs::write(path, [])?;
    }
    let selection = FolderSelection::new(FolderDepth::Recursive);
    let found = candidates(&root, &selection)?;
    assert_eq!(found, images.map(PathBuf::from));
    directory::remove_directory(root)
}

#[test]
fn an_unavailable_root_is_distinguishable_from_an_empty_directory() -> io::Result<()> {
    let root = directory::directory("missing-scan")?;
    let selection = FolderSelection::new(FolderDepth::Direct);
    assert!(matches!(
        FolderScanner::start(Path::new("."), &selection),
        Err(FolderScanIssue::RelativeRoot)
    ));
    assert!(matches!(
        FolderScanner::start(&root.join("missing"), &selection),
        Err(FolderScanIssue::Unavailable(ErrorKind::NotFound))
    ));
    let mut empty = FolderScanner::start(&root, &selection).map_err(io::Error::other)?;
    assert!(empty.next().is_none());
    assert!(empty.next().is_none());
    drop(empty);
    directory::remove_directory(root)
}

#[test]
fn the_selected_root_may_be_a_link_but_links_below_it_are_reported() -> io::Result<()> {
    let area = directory::directory("links")?;
    let root = area.join("screenshots");
    let other = area.join("unrelated");
    let selected = area.join("selected");
    fs::create_dir(&root)?;
    fs::create_dir(&other)?;
    fs::write(root.join("allowed.png"), [])?;
    fs::write(other.join("unexpected.jpg"), [])?;
    super::link_directory(&area, "screenshots", "selected")?;
    super::link_directory(&area, "unrelated", "screenshots/redirect")?;
    let selection = FolderSelection::new(FolderDepth::Recursive);
    let results = FolderScanner::start(&selected, &selection)
        .map_err(io::Error::other)?
        .collect::<Vec<_>>();
    directory::remove_directory(area)?;
    assert_eq!(results.len(), 2);
    assert!(results.contains(&Ok(PathBuf::from("allowed.png"))));
    assert!(results.contains(&Err(FolderScanIssue::LinkSkipped)));
    Ok(())
}

#[cfg(unix)]
#[test]
fn replacing_a_parent_with_a_link_cannot_contribute_candidates() -> io::Result<()> {
    let area = directory::directory("swapped")?.canonicalize()?;
    let root = area.join("screenshots");
    let branch = root.join("branch");
    let original = area.join("original");
    let other = area.join("other");
    for folder in [&branch, &other] {
        let leaf = folder.join("leaf");
        fs::create_dir_all(&leaf)?;
        fs::write(leaf.join("a.jpg"), [])?;
        fs::write(leaf.join("b.jpg"), [])?;
    }
    let selection = FolderSelection::new(FolderDepth::Recursive);
    let mut scan = FolderScanner::start(&root, &selection).map_err(io::Error::other)?;
    assert!(matches!(scan.next(), Some(Ok(_))));
    assert!(branch.starts_with(&area) && original.starts_with(&area));
    fs::rename(&branch, original)?;
    super::link_directory(&area, "other", "screenshots/branch")?;
    let rest = scan.collect::<Vec<_>>();
    let fresh = FolderScanner::start(&root, &selection)
        .map_err(io::Error::other)?
        .collect::<Vec<_>>();
    directory::remove_directory(area)?;
    assert!(rest.iter().all(Result::is_err));
    assert_eq!(fresh, [Err(FolderScanIssue::LinkSkipped)]);
    Ok(())
}

#[test]
fn a_later_redirect_cannot_contribute_foreign_files() -> io::Result<()> {
    let area = directory::directory("swapped-entry")?;
    let root = area.join("screenshots");
    fs::create_dir(&root)?;
    fs::create_dir(area.join("unrelated"))?;
    fs::write(area.join("unrelated/outside.png"), [])?;
    for name in ["a.jpg", "b.jpg", "c.jpg"] {
        fs::write(root.join(name), [])?;
    }
    let selection = FolderSelection::new(FolderDepth::Recursive);
    let mut scan = FolderScanner::start(&root, &selection).map_err(io::Error::other)?;
    let first = scan
        .next()
        .transpose()
        .map_err(io::Error::other)?
        .ok_or_else(|| io::Error::other("missing first candidate"))?;
    let redirect = if first == Path::new("a.jpg") {
        "b.jpg"
    } else {
        "a.jpg"
    };
    fs::remove_file(root.join(redirect))?;
    super::link_directory(&area, "unrelated", &format!("screenshots/{redirect}"))?;
    let rest = scan.collect::<Vec<_>>();
    let fresh = FolderScanner::start(&root, &selection)
        .map_err(io::Error::other)?
        .collect::<Vec<_>>();
    directory::remove_directory(area)?;
    assert!(
        rest.iter()
            .flatten()
            .all(|path| path.components().count() == 1 && path != Path::new(redirect))
    );
    assert_eq!(fresh.len(), 3);
    assert!(fresh.contains(&Err(FolderScanIssue::LinkSkipped)));
    assert_eq!(fresh.iter().filter(|item| item.is_ok()).count(), 2);
    Ok(())
}

#[test]
fn custom_extensions_replace_defaults_but_keep_the_hdr_notice_types() -> io::Result<()> {
    let root = directory::directory("selection")?;
    let images = [
        "a.JpG", "b.myType", "c.JXR", "d.avif", "e.exr", "f.heic", "g.heif",
    ];
    for name in images
        .into_iter()
        .chain(["one.jpeg", "two.png", "three.bmp", "four.myType.txt"])
    {
        fs::write(root.join(name), [])?;
    }
    let selection =
        FolderSelection::with_extensions(FolderDepth::Direct, &["jpg", "MYTYPE", "mytype"])
            .map_err(io::Error::other)?;
    assert_eq!(candidates(&root, &selection)?, images.map(PathBuf::from));
    let only_hdr =
        FolderSelection::with_extensions(FolderDepth::Direct, &[]).map_err(io::Error::other)?;
    assert_eq!(
        candidates(&root, &only_hdr)?,
        images[2..].iter().map(PathBuf::from).collect::<Vec<_>>()
    );
    directory::remove_directory(root)
}

#[test]
fn an_invalid_extension_rejects_the_whole_selection() {
    for bad in [
        "", " ", " jpg", "jpg ", "j\0pg", ".jpg", "a.b", "a/b", r"a\b",
    ] {
        let suffixes = ["jpg", bad];
        let result = FolderSelection::with_extensions(FolderDepth::Direct, &suffixes);
        assert!(result.is_err(), "{bad:?}");
    }
}
