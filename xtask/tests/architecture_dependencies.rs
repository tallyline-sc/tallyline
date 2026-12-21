// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks declared Cargo dependencies against the context map.

use serde_json::json;
use xtask::architecture;

#[test]
fn game_context_rejects_platform_access_even_on_renamed_target_specific_edges() {
    for kind in [json!(null), json!("dev"), json!("build")] {
        let graph = |name| {
            json!({
                "workspace_members": ["game", "kernel", "platform"],
                "packages": [
                    {"id":"game", "name":"tallyline-game", "dependencies":[
                        {"name":name, "rename":"helper", "kind":kind, "target":"cfg(windows)"}
                    ]},
                    {"id":"kernel", "name":"tallyline-shared-kernel", "dependencies":[]},
                    {"id":"platform", "name":"tallyline-adapter-platform", "dependencies":[]}
                ]
            })
        };
        let permitted = graph("tallyline-shared-kernel");
        assert!(architecture::violations(&permitted.to_string()).is_empty());
        for forbidden in ["tallyline-adapter-platform", "windows-sys", "libc"] {
            let findings = architecture::violations(&graph(forbidden).to_string());
            assert!(
                findings
                    .iter()
                    .any(|finding| finding.0.contains("tallyline-game")
                        && finding.0.contains(forbidden)),
                "{kind} {forbidden}: {findings:?}"
            );
        }
    }
}

#[test]
fn a_domain_test_cannot_depend_on_a_renamed_storage_adapter() {
    let graph = json!({
        "workspace_members": ["domain", "storage"],
        "packages": [
            {"id":"domain", "name":"tallyline-reporting", "dependencies":[
                {"name":"tallyline-adapter-storage", "rename":"test_store", "kind":"dev"}
            ]},
            {"id":"storage", "name":"tallyline-adapter-storage", "dependencies":[]}
        ]
    });
    let findings = architecture::violations(&graph.to_string());
    assert!(
        findings.iter().any(|finding| {
            finding.0.contains("tallyline-reporting")
                && finding.0.contains("tallyline-adapter-storage")
                && finding.0.contains("development")
        }),
        "{findings:?}"
    );
}

#[test]
fn only_workflow_tests_can_wire_the_integration_adapters_without_a_production_cycle() {
    for adapter in ["storage", "files", "platform"] {
        let mut graph = json!({
            "workspace_members":["flow", "adapter"],
            "packages":[
                {"id":"flow","name":"tallyline-workflows","dependencies":[
                    {"name":format!("tallyline-adapter-{adapter}"),"kind":"dev"}
                ]},
                {"id":"adapter","name":format!("tallyline-adapter-{adapter}"),"dependencies":[
                    {"name":"tallyline-workflows","kind":null}
                ]}
            ]
        });
        let findings = architecture::violations(&graph.to_string());
        assert!(findings.is_empty(), "{adapter}: {findings:?}");
        graph["packages"][0]["dependencies"][0]["kind"] = json!(null);
        assert!(
            architecture::violations(&graph.to_string())
                .iter()
                .any(|v| v.0.contains("cycle"))
        );
    }
}

#[test]
fn core_test_tools_are_scoped_to_the_context_that_needs_them() {
    for (owner, tool) in [
        ("tallyline-recognition", "proptest"),
        ("tallyline-submission", "tokio"),
        ("tallyline-workflows", "rusqlite"),
        ("tallyline-workflows", "tempfile"),
        ("tallyline-workflows", "tokio"),
        ("tallyline-workflows", "wiremock"),
    ] {
        let mut graph = json!({
            "workspace_members":["core"],
            "packages":[{"id":"core", "name":owner, "dependencies":[
                {"name":tool, "kind":"dev"}
            ]}]
        });
        assert!(
            architecture::violations(&graph.to_string()).is_empty(),
            "{owner} {tool}"
        );
        graph["packages"][0]["name"] = json!("tallyline-shared-kernel");
        assert!(
            !architecture::violations(&graph.to_string()).is_empty(),
            "{tool}"
        );
    }
}

#[test]
fn incomplete_or_ambiguous_workspace_metadata_cannot_hide_edges() {
    let package = json!({"id":"one","name":"tallyline-game","dependencies":[]});
    for invalid in [
        json!({"packages":[]}),
        json!({"packages":[],"workspace_members":[]}),
        json!({"packages":[],"workspace_members":["missing"]}),
        json!({"packages":[package],"workspace_members":["one", "one"]}),
        json!({"packages":[package, package],"workspace_members":["one"]}),
        json!({"packages":[package, {"id":"two","name":"tallyline-game","dependencies":[]}],
            "workspace_members":["one","two"]}),
        json!({"packages":[{"id":"one","name":"tallyline-game"}],"workspace_members":["one"]}),
        json!({"packages":[{"id":"one","name":"tallyline-game","dependencies":[
            {"name":"tracing","kind":"unrecognised"}
        ]}],"workspace_members":["one"]}),
    ] {
        assert!(
            !architecture::violations(&invalid.to_string()).is_empty(),
            "{invalid}"
        );
    }
}

#[test]
fn adapter_tests_cannot_hide_a_local_edge_by_omitting_the_target_member() {
    let graph = json!({
        "workspace_members":["uex"],
        "packages":[{"id":"uex","name":"tallyline-adapter-uex","dependencies":[
            {"name":"tallyline-adapter-storage","kind":"dev","path":"/workspace/crates/storage"}
        ]}]
    });
    let findings = architecture::violations(&graph.to_string());
    assert!(
        findings
            .iter()
            .any(|finding| finding.0.contains("tallyline-adapter-storage")),
        "{findings:?}"
    );
}

#[test]
fn a_name_match_cannot_substitute_another_copy_for_an_allowed_member() {
    let mut graph = json!({
        "workspace_members":["flow", "adapter"],
        "packages":[
            {"id":"flow","name":"tallyline-workflows","dependencies":[
                {"name":"tallyline-adapter-storage","kind":"dev","path":"/repo/crates/storage"}
            ]},
            {"id":"adapter","name":"tallyline-adapter-storage",
                "manifest_path":"/repo/crates/storage/Cargo.toml","dependencies":[]}
        ]
    });
    let findings = architecture::violations(&graph.to_string());
    assert!(findings.is_empty(), "{findings:?}");
    graph["packages"][0]["dependencies"][0]["path"] = json!("/repo/other/storage");
    assert!(!architecture::violations(&graph.to_string()).is_empty());
    graph["packages"][0]["dependencies"][0]["path"] = json!(null);
    graph["packages"][0]["dependencies"][0]["source"] = json!("registry+https://example.invalid/");
    assert!(!architecture::violations(&graph.to_string()).is_empty());
}
