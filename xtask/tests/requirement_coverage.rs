// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Requirement coverage at the planning and libtest boundaries.

use xtask::requirement_coverage::{self, PassedTests};

const REQUIREMENTS: &str = "| R-UI-17a | Accessible tree | M |";

fn roadmap(state: &str) -> String {
    format!(
        "## Requirement coverage\n\n\
         | Milestone | Status | Requirements |\n\
         |---|---|---|\n\
         | M1 | {state} | R-UI-17a `:tree`, R-UI-17a `:readers` |\n\n\
         ### Verified outside the test suite\n\n\
         | Requirement | Verified by |\n\
         |---|---|\n\
         | R-UI-17a `:readers` | Narrator and Orca |"
    )
}

#[test]
fn an_absent_automated_part_warns_while_open_and_blocks_completion() {
    for state in ["open", "completed"] {
        let plan = roadmap(state);
        let report = requirement_coverage::assess(REQUIREMENTS, &plan, "", &PassedTests::default())
            .expect("valid split requirement");
        assert_eq!(report.passes(), state == "open");
        let gaps: Vec<_> = report.gaps().map(|gap| gap.tag.to_string()).collect();
        assert_eq!(gaps, ["R-UI-17a:tree"]);
    }
}

#[test]
fn only_a_listed_success_for_the_exact_part_counts() {
    let name = "widgets::r_ui_17a_q_tree__role_and_name";
    for state in ["open", "completed"] {
        let plan = roadmap(state);
        for (case, outcome, listed, covers) in [
            ("r_ui_17a__unsplit", "ok", true, false),
            ("r_ui_17a_q_readers__manual", "ok", true, false),
            (name, "ignored, no display", true, false),
            (name, "FAILED", true, false),
            (name, "ok", false, false),
            (name, "ok", true, true),
        ] {
            let listing = if listed {
                format!("{case}: test\n")
            } else {
                String::new()
            };
            let mut passed = PassedTests::default();
            passed.observe(&format!("test {case} ... {outcome}"));
            let report = requirement_coverage::assess(REQUIREMENTS, &plan, &listing, &passed)
                .expect("valid tags");
            assert_eq!(report.passes(), state == "open" || covers);
            assert_eq!(
                report.gaps().count(),
                usize::from(!covers),
                "{case} {outcome}"
            );
        }
    }
}

#[test]
fn the_live_plan_expands_ranges_and_assigns_each_external_method_to_its_parts() {
    let report = requirement_coverage::assess(
        include_str!("../../docs/plan/01-requirements.md"),
        include_str!("../../docs/plan/04-roadmap.md"),
        "",
        &PassedTests::default(),
    )
    .expect("consistent live planning tables");
    let missing: Vec<_> = report.gaps().map(|gap| gap.tag.to_string()).collect();
    for tag in [
        "R-SCOPE-2:model",
        "R-MAN-6",
        "R-UI-17a:tree",
        "R-VAL-2a:ocr",
    ] {
        assert!(missing.iter().any(|name| name == tag), "expected {tag}");
    }
    for tag in [
        "R-SCOPE-2:ui",
        "R-SCOPE-3",
        "R-QA-2:required",
        "R-QA-2:started",
    ] {
        assert!(missing.iter().all(|name| name != tag), "unexpected {tag}");
    }
}

#[test]
fn broken_tables_cannot_make_mandatory_work_disappear() {
    let valid = roadmap("completed");
    for invalid in [
        roadmap("unrecognised"),
        valid.replace("R-UI-17a `:tree`", "R-UI-17a `:readers`"),
        valid.replace("R-UI-17a `:tree`", "R-UI-17a"),
        valid.replace("R-UI-17a `:tree`", "R-UI-17a `:Tree`"),
        valid.replace("R-UI-17a", "R-UI-99"),
        valid.replace("R-UI-17a", "R-UI-17…4294967295"),
        valid.replace("Narrator and Orca", ""),
        valid.replace(
            "R-UI-17a `:readers` | Narrator",
            "R-UI-17a `:other` | Narrator",
        ),
        valid.replace("## Requirement coverage", "## History"),
    ] {
        assert!(
            requirement_coverage::assess(REQUIREMENTS, &invalid, "", &PassedTests::default())
                .is_err(),
            "{invalid}"
        );
    }
    for invalid in [
        format!("{REQUIREMENTS}\n{REQUIREMENTS}"),
        format!("{REQUIREMENTS}\n| R-MAN-3 | No assignment | M |"),
    ] {
        assert!(
            requirement_coverage::assess(&invalid, &valid, "", &PassedTests::default()).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn the_workspace_run_emits_parseable_status_lines_for_the_coverage_gate() {
    let steps = xtask::check::plan();
    assert!(steps.iter().any(|step| matches!(step, xtask::check::Step::WorkspaceTests { args }
        if args == &["test", "--workspace", "--locked", "--", "--format", "pretty", "--color", "never"])));
}

#[test]
fn the_summary_keeps_named_external_checks_separate_from_passing_tests() {
    let plan = roadmap("open");
    let mut passed = PassedTests::default();
    passed.observe("test r_ui_17a_q_readers__probe ... ok");
    let report = requirement_coverage::assess(
        REQUIREMENTS,
        &plan,
        "r_ui_17a_q_readers__probe: test",
        &passed,
    )
    .expect("matching test and named external check");
    assert_eq!(report.mandatory, 2);
    assert_eq!(report.tested, 1);
    assert_eq!(report.external, 1);
    assert_eq!(report.gaps().count(), 1);
}

#[test]
fn a_malformed_assignment_cannot_leave_only_the_external_method() {
    let valid = roadmap("completed");
    for invalid in [
        "R-UI-17aa `:tree`",
        "R-UI-17a:tree2",
        "R-UI-17a:tree-trailing-",
        "R-UI-17a…18 `:tree`",
        "R-UI-17a `:tree`unexpected",
        "MISSING-ID `:tree`",
    ] {
        let plan = valid.replace("R-UI-17a `:tree`", invalid);
        assert!(
            requirement_coverage::assess(REQUIREMENTS, &plan, "", &PassedTests::default()).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn an_external_method_cannot_replace_the_test_for_a_mixed_control() {
    let plan = roadmap("completed").replace(
        "| R-UI-17a `:readers` | Narrator and Orca |",
        "| R-UI-17a `:readers` | Narrator and Orca |\n| R-UI-17a `:tree` | **Also test** Native bridge |",
    );
    let mut passed = PassedTests::default();
    let listing = "r_ui_17a_q_tree__probe: test";
    let missing = requirement_coverage::assess(REQUIREMENTS, &plan, listing, &passed)
        .expect("valid mixed control");
    assert!(!missing.passes());
    passed.observe("test r_ui_17a_q_tree__probe ... ok");
    let checked = requirement_coverage::assess(REQUIREMENTS, &plan, listing, &passed)
        .expect("valid mixed control");
    assert!(checked.passes());
    assert_eq!(checked.external, 2);
    assert_eq!(checked.tested, 1);
}

#[test]
fn requirement_rows_are_independent_of_markdown_padding() {
    use xtask::listing;
    use xtask::registry::Registry;

    let plan = roadmap("completed");
    for padding in ["", "  ", "\t"] {
        let requirements = format!("{REQUIREMENTS}\n|{padding}R-MAN-7 | Unassigned | M |");
        assert!(
            requirement_coverage::assess(&requirements, &plan, "", &PassedTests::default())
                .is_err(),
            "missed mandatory row {requirements}"
        );
        let registry = Registry::from_documents(&requirements, &plan);
        assert!(listing::check_listing("r_man_7__saved: test", &registry).is_empty());
    }
}

#[test]
fn the_listing_and_the_gate_agree_on_inline_qualified_ranges() {
    use xtask::listing;
    use xtask::registry::Registry;

    let requirements = format!("{REQUIREMENTS}\n| R-UI-10 | First | M |\n| R-UI-11 | Second | M |");
    let plan = roadmap("completed").replace("R-UI-17a `:tree`", "R-UI-10…11 `:manual`");
    let registry = Registry::from_documents(&requirements, &plan);
    let list = "r_ui_10_q_manual__first: test\nr_ui_11_q_manual__second: test";
    let problems = listing::check_listing(list, &registry);
    assert!(problems.is_empty(), "{problems:?}");
    let mut passed = PassedTests::default();
    passed.observe("test r_ui_10_q_manual__first ... ok");
    passed.observe("test r_ui_11_q_manual__second ... ok");
    let checked = requirement_coverage::assess(&requirements, &plan, list, &passed)
        .expect("valid qualified range");
    assert!(checked.passes());
    assert_eq!(checked.tested, 2);
}
