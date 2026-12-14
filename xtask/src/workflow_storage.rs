// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit download settings in the repository and its block-style Actions workflows.

use crate::guard_problem::Problem;

const CHECKOUT: &str = "actions/checkout@";
const INDENT: usize = 2;
const SKIP: &str = "GIT_LFS_SKIP_SMUDGE";
pub(crate) const POLICY: &str = ".lfsconfig";

pub(crate) fn excludes_corpus(text: &str) -> bool {
    text.lines()
        .map(|line| line.trim_matches([' ', '\t']))
        .filter(|line| !line.is_empty())
        .eq(["[lfs]", "fetchexclude = corpus/public/**"])
}

pub(crate) fn check(path: &str, text: &str) -> Vec<Problem> {
    if !path.starts_with(".github/workflows/")
        || !matches!(path.rsplit('.').next(), Some("yaml" | "yml"))
    {
        return Vec::new();
    }
    let mut problems = Vec::new();
    let mut has_checkout = false;
    let mut lines = text.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        let content = line.trim_start();
        if content.starts_with('#') {
            continue;
        }
        if requests_download(content) {
            problems.push(Problem::LfsDownload(index + 1));
        }
        if !contains_ignore_case(content, CHECKOUT) {
            continue;
        }
        has_checkout = true;
        let property = content.strip_prefix("- ").unwrap_or(content);
        let indent = line.len() - property.len();
        if !property
            .strip_prefix("uses: ")
            .is_some_and(|action| action.starts_with(CHECKOUT))
            || !disables_downloads(lines.clone().map(|(_, line)| line), indent)
        {
            problems.push(Problem::CheckoutWithoutLfsOptOut(index + 1));
        }
    }
    if has_checkout && !skips_smudge(text) {
        problems.push(Problem::MissingLfsSkip);
    }
    problems
}

fn contains_ignore_case(line: &str, needle: &str) -> bool {
    line.as_bytes()
        .windows(needle.len())
        .any(|part| part.eq_ignore_ascii_case(needle.as_bytes()))
}

fn skips_smudge(text: &str) -> bool {
    let mut workflow_env = false;
    let mut enabled = false;
    for line in text.lines() {
        let content = line.trim();
        if content.is_empty() || content.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            workflow_env = content == "env:";
        }
        if contains_ignore_case(content, SKIP) {
            if enabled || !workflow_env || indent != INDENT || content != "GIT_LFS_SKIP_SMUDGE: '1'"
            {
                return false;
            }
            enabled = true;
        }
    }
    enabled
}

fn requests_download(line: &str) -> bool {
    let mut previous_is_lfs = false;
    for word in line
        .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_'))
        .filter(|word| !word.is_empty())
    {
        if previous_is_lfs
            && ["fetch", "pull", "smudge"]
                .iter()
                .any(|command| word.eq_ignore_ascii_case(command))
        {
            return true;
        }
        previous_is_lfs = word.eq_ignore_ascii_case("lfs") || word.eq_ignore_ascii_case("git-lfs");
    }
    false
}

fn disables_downloads<'a>(lines: impl Iterator<Item = &'a str>, indent: usize) -> bool {
    let mut in_inputs = false;
    let mut disabled = false;
    for line in lines {
        let content = line.trim_start();
        if content.is_empty() || content.starts_with('#') {
            continue;
        }
        let level = line.len() - content.len();
        if level < indent {
            break;
        }
        if level == indent {
            in_inputs = content.trim_end() == "with:";
        } else if in_inputs
            && level == indent + INDENT
            && content.split_once(':').is_some_and(|(key, _)| {
                key.trim_end()
                    .trim_matches(['\'', '"'])
                    .eq_ignore_ascii_case("lfs")
            })
        {
            if disabled || content.trim_end() != "lfs: false" {
                return false;
            }
            disabled = true;
        }
    }
    disabled
}
