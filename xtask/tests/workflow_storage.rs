// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automatic downloads of corpus images are disabled under O-43.

use xtask::guard::{self, SourceFile};

const WORKFLOW: &str = ".github/workflows/check.yml";
const CHECKOUT: &str = "name: Build
env:
  GIT_LFS_SKIP_SMUDGE: '1'
jobs:
  verify:
    steps:
      - name: Fetch sources
        uses: actions/checkout@revision
        with:
          persist-credentials: false
          lfs: false
";

fn findings(text: &str) -> Vec<guard::Finding> {
    guard::scan(&[SourceFile {
        path: WORKFLOW.into(),
        text: text.into(),
    }])
}

#[test]
fn every_checkout_must_explicitly_disable_large_file_downloads_in_its_own_inputs() {
    assert!(findings(CHECKOUT).is_empty());
    let extra = "      - uses: actions/checkout@revision
        with:
          fetch-depth: 0
          lfs: false
";
    let both = format!("{CHECKOUT}{extra}");
    assert!(findings(&both).is_empty());
    for line in [
        "",
        "          lfs: true",
        "          lfs: false\n          LFS: true",
        "          lfs: false\n          'lfs': true",
        "        env:\n          lfs: false",
        "          lfs: ${{ inputs.images }}",
    ] {
        let workflow = both.replacen("          lfs: false", line, 1);
        let problems = findings(&workflow);
        assert_eq!(problems.len(), 1, "{workflow} {problems:?}");
        assert_eq!(problems[0].file, WORKFLOW);
        assert!(problems[0].problem.to_string().contains("lfs: false"));
    }
}

#[test]
fn disabling_checkout_downloads_cannot_be_undone_by_an_explicit_transfer_step() {
    for transfer in [
        "git lfs pull",
        "git    lfs   fetch --all",
        "git-lfs smudge",
        "git -C sources lfs pull --include='corpus/public/**'",
        "git LFS fetch",
    ] {
        let workflow = format!("{CHECKOUT}      - run: {transfer}\n");
        let problems = findings(&workflow);
        assert_eq!(problems.len(), 1, "{workflow} {problems:?}");
        assert_eq!(problems[0].file, WORKFLOW);
    }
    let offline = format!("{CHECKOUT}      - run: git lfs ls-files\n");
    assert!(findings(&offline).is_empty());
}

#[test]
fn the_skip_flag_applies_to_the_entire_workflow_and_cannot_be_cancelled_by_a_step() {
    let flag = "  GIT_LFS_SKIP_SMUDGE: '1'";
    for disabled in [
        "",
        "  GIT_LFS_SKIP_SMUDGE: '0'",
        "  GIT_LFS_SKIP_SMUDGE: ${{ inputs.skip }}",
    ] {
        assert!(!findings(&CHECKOUT.replace(flag, disabled)).is_empty());
    }
    let override_step = format!("{CHECKOUT}        env:\n          GIT_LFS_SKIP_SMUDGE: '0'\n");
    assert!(!findings(&override_step).is_empty());
    let local_only = CHECKOUT.replace("env:\n", "").replace(flag, "");
    assert!(
        !findings(&override_step.replace("GIT_LFS_SKIP_SMUDGE: '0'", "git_lfs_skip_smudge: '0'"))
            .is_empty()
    );
    let step_flag = format!("{local_only}        env:\n          GIT_LFS_SKIP_SMUDGE: '1'\n");
    assert!(!findings(&step_flag).is_empty());
    let inherited = CHECKOUT
        .replace("actions/checkout@", "Actions/Checkout@")
        .replace(flag, "");
    assert!(!findings(&inherited).is_empty());
    let unrelated = "jobs:\n  report:\n    runs-on: ubuntu-latest\n";
    assert!(findings(unrelated).is_empty());
}

fn policy(text: &str) -> SourceFile {
    SourceFile {
        path: ".lfsconfig".into(),
        text: text.into(),
    }
}

#[test]
fn the_repository_requires_an_explicit_opt_in_for_corpus_downloads() {
    let config = policy("[lfs]\r\n\tfetchexclude = corpus/public/**\r\n");
    assert!(guard::scan_repository(&[config]).is_empty());
    for text in [
        "",
        "[lfs]\nfetchexclude = corpus/public/levski-01/**",
        "[lfs]\nfetchexclude = corpus/public/**\nfetchexclude =",
        "[lfs]\nfetchexclude = corpus/public/**\nfetchinclude = corpus/public/**",
        "[lfs]\nfetchexclude = corpus/public/*",
    ] {
        let problems = guard::scan_repository(&[policy(text)]);
        assert_eq!(problems.len(), 1, "{text}");
        assert_eq!(problems[0].file, ".lfsconfig");
        assert!(problems[0].problem.to_string().contains("fetchexclude"));
    }
}

#[test]
fn the_complete_checkout_check_refuses_an_absent_download_policy() {
    let nested = SourceFile {
        path: "subdirectory/.lfsconfig".into(),
        text: "[lfs]\nfetchexclude = corpus/public/**".into(),
    };
    let problems = guard::scan_repository(&[nested]);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].file, ".lfsconfig");
    assert!(problems[0].problem.to_string().contains("fetchexclude"));
}
