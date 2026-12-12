// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows SDK declaration, feature and consumer contracts.

use super::metadata;
use crate::native::{resolved_credential_violations, violations};
use crate::owned_process_scope;
use serde_json::{Value, json};

const WINDOWS: &str = "x86_64-pc-windows-msvc";
const LINUX: &str = "x86_64-unknown-linux-gnu";

fn accepted(graph: &Value, target: &str) -> bool {
    owned_process_scope::violations(&graph.to_string(), target)
        .unwrap()
        .is_empty()
}

fn credentials_accepted(graph: &Value) -> bool {
    resolved_credential_violations(&graph.to_string())
        .unwrap()
        .is_empty()
}

fn node<'a>(graph: &'a mut Value, id: &str) -> &'a mut Value {
    graph["resolve"]["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|node| node["id"] == id)
        .unwrap()
}

fn windows_sdk_graph() -> Value {
    let review: Value = serde_json::from_str(include_str!(
        "../../../supply-chain/owned-process-windows.json"
    ))
    .unwrap();
    let mut input = metadata("windows-sys", "0.101.0", &[], true);
    input["packages"][0] = json!({
        "id":"root", "name":"tallyline-adapter-platform", "version":"0.1.0", "source":null,
        "dependencies":[{
            "name":"windows-sys", "req":"=0.101.0", "uses_default_features":false,
            "features":["Win32_Security", "Win32_System_JobObjects", "Win32_System_Pipes", "Win32_System_IO"],
            "target":WINDOWS, "kind":null, "rename":null, "optional":false, "registry":null,
            "source":"registry+https://github.com/rust-lang/crates.io-index"
        }]
    });
    input["packages"].as_array_mut().unwrap().extend([
        json!({"id":"link","name":"windows-link","version":"0.101.0"}),
        json!({"id":"older","name":"windows-sys","version":"0.61.2"}),
        json!({"id":"other-link","name":"windows-link","version":"0.2.1"}),
        json!({"id":"other","name":"other","version":"1.0.0"}),
    ]);
    input["resolve"]["nodes"] = json!([
        {"id":"root","features":[],"deps":[
            {"name":"windows_sys","pkg":"restricted"}, {"name":"other","pkg":"other"}
        ]},
        {"id":"restricted","features":review["resolved_features"],
            "deps":[{"name":"windows_link","pkg":"link"}]},
        {"id":"link","features":[],"deps":[]},
        {"id":"older","features":review["compatibility"]["resolved_features"],
            "deps":[{"name":"windows_link","pkg":"other-link"}]},
        {"id":"other-link","features":[],"deps":[]},
        {"id":"other","features":[],"deps":[{"name":"windows_sys","pkg":"older"}]}
    ]);
    input
}

#[test]
fn unrelated_owners_cannot_activate_the_platform_sdk() {
    for name in ["windows-sys", "windows-link"] {
        let input = metadata(name, "0.101.0", &[], true).to_string();
        assert!(violations(&input).unwrap().is_empty());
        assert!(
            resolved_credential_violations(&input)
                .unwrap()
                .iter()
                .any(|finding| finding.contains(name))
        );
    }
}

#[test]
fn off_target_zbus_windows_helpers_cannot_activate_in_resolved_target_units() {
    for feature in [
        "Win32_NetworkManagement",
        "Win32_NetworkManagement_IpHelper",
        "Win32_Security_Authorization",
    ] {
        let input = metadata("windows-sys", "0.61.2", &[feature], true).to_string();
        assert!(violations(&input).unwrap().is_empty());
        assert!(
            resolved_credential_violations(&input)
                .unwrap()
                .iter()
                .any(|finding| finding.contains("off-target zbus")),
            "{feature}"
        );
    }
}

#[test]
fn windows_requires_a_resolved_sdk_for_the_workspace() {
    let mut input = windows_sdk_graph();
    input["resolve"]["nodes"] = json!([]);
    assert!(!accepted(&input, WINDOWS));
}

#[test]
fn linux_rejects_older_windows_bindings_without_job_objects() {
    for version in ["0.52.0", "0.59.0"] {
        let input = metadata("windows-sys", version, &[], true);
        assert!(!accepted(&input, LINUX));
    }
}

#[test]
fn windows_link_must_have_no_extra_features() {
    for id in ["link", "other-link"] {
        let mut input = windows_sdk_graph();
        node(&mut input, id)["features"] = json!(["unexpected"]);
        assert!(!accepted(&input, WINDOWS));
    }
}

#[test]
fn windows_bindings_are_paired_per_consumer_and_absent_on_linux() {
    let mut input = windows_sdk_graph();
    assert!(accepted(&input, WINDOWS));
    assert!(credentials_accepted(&input));
    assert!(!accepted(&input, LINUX));
    input["resolve"]["nodes"] = json!([{"id":"root","features":[],"deps":[]}]);
    assert!(accepted(&input, LINUX));
    assert!(!accepted(&input, WINDOWS));
}

#[test]
fn resolved_profiles_reject_swapped_links_and_changed_features() {
    for (sdk, wrong_link) in [("restricted", "other-link"), ("older", "link")] {
        let mut input = windows_sdk_graph();
        node(&mut input, sdk)["deps"][0]["pkg"] = json!(wrong_link);
        assert!(!accepted(&input, WINDOWS));
        let mut input = windows_sdk_graph();
        node(&mut input, sdk)["features"] = json!([]);
        assert!(!accepted(&input, WINDOWS));
        let mut input = windows_sdk_graph();
        node(&mut input, sdk)["features"]
            .as_array_mut()
            .unwrap()
            .push(json!("Win32_NetworkManagement_IpHelper"));
        assert!(!accepted(&input, WINDOWS));
        assert!(!credentials_accepted(&input));
    }
}

#[test]
fn aliases_cannot_grant_workspace_or_transitive_access_to_the_other_pair() {
    for (owner, sdk, link) in [
        ("root", "older", "other-link"),
        ("other", "restricted", "link"),
    ] {
        for id in [sdk, link] {
            let mut input = windows_sdk_graph();
            node(&mut input, owner)["deps"]
                .as_array_mut()
                .unwrap()
                .push(json!({"name":"alias","pkg":id}));
            assert!(!credentials_accepted(&input));
            if owner == "other" {
                assert!(!accepted(&input, WINDOWS));
            }
        }
    }
}

#[test]
fn additional_owners_cannot_request_individual_packet_features() {
    let mut additional_owner = windows_sdk_graph();
    additional_owner["packages"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "id": "foreign", "name": "tallyline-app", "version": "0.0.0", "source": null,
            "dependencies": [{
                "name": "windows-sys", "req": "=0.61.2", "uses_default_features": false,
                "features": ["Win32_System_Pipes"], "target": WINDOWS,
                "kind": null, "rename": null, "optional": false, "registry": null,
                "source": "registry+https://github.com/rust-lang/crates.io-index"
            }]
        }));
    additional_owner["workspace_members"]
        .as_array_mut()
        .unwrap()
        .push(json!("foreign"));
    assert!(
        !accepted(&additional_owner, WINDOWS),
        "an additional Pipes-only owner must be rejected while the approved edge remains"
    );
    for feature in ["Win32_Security", "Win32_System_Pipes", "Win32_System_IO"] {
        for owner in ["tallyline-app", "tallyline-adapter-platform"] {
            let mut changed = additional_owner.clone();
            let foreign = changed["packages"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap();
            foreign["name"] = json!(owner);
            foreign["version"] = json!("0.1.0");
            foreign["dependencies"][0]["features"] = json!([feature]);
            foreign["dependencies"][0]["target"] = json!("cfg(windows)");
            assert!(!accepted(&changed, WINDOWS), "{feature}: {owner}");
        }
    }
}

#[test]
fn owned_process_job_scope_requires_exact_owner_target_version_and_features() {
    let input = windows_sdk_graph();
    for (field, bad) in [
        ("target", json!("cfg(windows)")),
        ("req", json!("=0.61.1")),
        ("uses_default_features", json!(true)),
        (
            "features",
            json!(["Win32_System_JobObjects", "Win32_Security_Authorization"]),
        ),
        ("source", json!("git+https://example.invalid/sdk")),
    ] {
        let mut changed = input.clone();
        changed["packages"][0]["dependencies"][0][field] = bad;
        assert!(!accepted(&changed, WINDOWS), "{field}");
    }
    for owner in ["renamed-platform", "zbus", "tallyline-app"] {
        let mut changed = input.clone();
        changed["packages"][0]["name"] = json!(owner);
        assert!(!accepted(&changed, WINDOWS), "{owner}");
    }
    let mut foreign_owner = input.clone();
    foreign_owner["packages"][0]["source"] =
        json!("registry+https://github.com/rust-lang/crates.io-index");
    assert!(!accepted(&foreign_owner, WINDOWS));
    let mut nonmember_owner = input.clone();
    nonmember_owner["workspace_members"] = json!(["restricted"]);
    assert!(!accepted(&nonmember_owner, WINDOWS));
}

#[test]
fn job_objects_are_bound_to_the_registered_sdk() {
    let input = windows_sdk_graph();
    let mut wrong_version = input.clone();
    wrong_version["packages"][1]["version"] = json!("99.0.0");
    assert!(!accepted(&wrong_version, WINDOWS));
    let mut extra = input;
    node(&mut extra, "restricted")["features"] = json!(["Win32_System_JobObjects", "unexpected"]);
    assert!(!accepted(&extra, WINDOWS));
}
