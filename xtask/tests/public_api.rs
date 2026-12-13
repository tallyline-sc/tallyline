// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public boundaries of context crates in the Cargo workspace.

use serde_json::json;
use xtask::guard::SourceFile;
use xtask::public_api;

fn metadata(name: &str) -> String {
    json!({
        "workspace_root": "/ws",
        "workspace_members": ["member"],
        "packages": [{
            "name": name, "id": "member",
            "manifest_path": "/ws/crates/context/Cargo.toml",
            "targets": [
                {"kind":["lib"], "src_path":"/ws/crates/context/src/lib.rs"},
                {"kind":["test"], "src_path":"/ws/crates/context/tests/actions.rs"}
            ]
        }]
    })
    .to_string()
}

fn source(path: &str, text: &str) -> SourceFile {
    SourceFile {
        path: format!("crates/context/src/{path}"),
        text: text.to_owned(),
    }
}

fn context(root: &str) -> [SourceFile; 3] {
    [
        source("lib.rs", root),
        source("api.rs", "pub mod model; pub trait Load {}"),
        source("api/model.rs", "pub struct Event;"),
    ]
}

#[test]
fn core_exports_only_its_api_at_the_crate_root() {
    let member = metadata("tallyline-game");
    let mut files = context(
        r##"pub
            mod api;
            pub(crate) mod service;
            mod inner { pub struct Hidden; }
            const TEXT: &str = r#"pub mod unexpected;"#;
            /* pub use service::Engine; */
        "##,
    );
    assert!(public_api::violations(&member, &files).is_empty());
    files[0].text.push_str("pub use service::Engine;");
    let findings = public_api::violations(&member, &files);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].0.contains("crates/context/src/lib.rs"));
    assert!(findings[0].0.contains("Engine"));
    assert!(public_api::violations(&metadata("tallyline-egui"), &files).is_empty());
}

#[test]
fn libraries_must_expose_one_unconditional_api_and_model_module() {
    let member = metadata("tallyline-workflows");
    for root in [
        "pub(crate) mod api;",
        "pub mod api; pub mod api;",
        "pub mod api; pub const LIMIT: u8 = 1;",
        "pub mod api; pub fn extra() {}",
        "pub mod api; #[cfg(test)] pub mod extra;",
        "pub mod api; pub use crate::private::*;",
        "pub mod api; include!(\"extra.rs\");",
        "pub mod api; pub struct Invalid(",
    ] {
        assert!(
            !public_api::violations(&member, &context(root)).is_empty(),
            "{root}"
        );
    }
    let mut files = context("pub mod api;");
    for api in [
        "pub(crate) mod model;",
        "pub mod model; pub mod model;",
        "pub mod model {}",
        "#[path = \"other.rs\"] pub mod model;",
        "#[cfg(unix)] pub mod model;",
        "pub mod model; pub mod private;",
        "pub mod model; pub type",
    ] {
        files[1].text = api.to_owned();
        let findings = public_api::violations(&member, &files);
        assert!(
            findings
                .iter()
                .any(|finding| finding.0.contains("src/api.rs")),
            "{api}: {findings:?}"
        );
    }
    let files = context("pub mod api;");
    for count in 0..files.len() {
        assert!(!public_api::violations(&member, &files[..count]).is_empty());
    }
}

fn kernel() -> [SourceFile; 3] {
    [
        source(
            "lib.rs",
            include_str!("../../crates/shared-kernel/src/lib.rs"),
        ),
        source(
            "api.rs",
            include_str!("../../crates/shared-kernel/src/api.rs"),
        ),
        source(
            "api/model.rs",
            include_str!("../../crates/shared-kernel/src/api/model.rs"),
        ),
    ]
}

#[test]
fn kernel_snapshot_checks_exported_names_and_their_modules() {
    let member = metadata("tallyline-shared-kernel");
    let mut files = kernel();
    files[1]
        .text
        .push_str("pub use private::{self as extra, inner::{Original as Alias, Other}};");
    let findings = public_api::violations(&member, &files);
    for name in ["api::extra", "api::Alias", "api::Other"] {
        assert!(
            findings.iter().any(|finding| finding.0.contains(name)),
            "{findings:?}"
        );
    }
    let mut files = kernel();
    files[2].text = files[2]
        .text
        .replace("pub struct RowId", "pub(crate) struct RowId");
    files[1].text.push_str("pub struct RowId;");
    let findings = public_api::violations(&member, &files);
    for name in ["api::model::RowId", "api::RowId"] {
        assert!(
            findings.iter().any(|finding| finding.0.contains(name)),
            "{findings:?}"
        );
    }
}

#[test]
fn kernel_snapshot_accepts_grouped_aliases_and_excludes_methods() {
    let mut files = kernel();
    files[2].text = files[2].text.replace(
        "pub use crate::decimal::{InvalidDecimal, PricePerScu, ScuQuantity};",
        "pub use crate::{decimal::{InvalidDecimal, PricePerScu as r#PricePerScu, ScuQuantity}};",
    );
    files[2]
        .text
        .push_str("impl RowId { pub fn value(&self) {} }");
    let findings = public_api::violations(&metadata("tallyline-shared-kernel"), &files);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn inner_attributes_cannot_remove_a_required_module() {
    let member = metadata("tallyline-game");
    for attr in ["#![cfg(test)]", "#![cfg_attr(unix, cfg(test))]"] {
        for index in 0..3 {
            let mut files = context("pub mod api;");
            files[index].text.insert_str(0, attr);
            let findings = public_api::violations(&member, &files);
            assert!(
                findings
                    .iter()
                    .any(|finding| finding.0.contains(&files[index].path)),
                "{index}: {findings:?}"
            );
        }
    }
}

#[test]
fn private_macros_are_allowed_but_exported_macros_are_not() {
    let member = metadata("tallyline-game");
    let mut files =
        context("pub mod api; extern crate self as local; macro_rules! local_name { () => {} }");
    let findings = public_api::violations(&member, &files);
    assert!(findings.is_empty(), "{findings:?}");
    for export in ["#[macro_export]", "#[cfg_attr(test, macro_export)]"] {
        files[0].text = format!("pub mod api; {export} macro_rules! extra {{ () => {{}} }}");
        assert!(!public_api::violations(&member, &files).is_empty());
    }
}

#[test]
fn directly_reexporting_the_model_module_creates_an_extra_path() {
    let member = metadata("tallyline-game");
    for alias in [
        "self::model as alternate",
        "crate::api::model as alternate",
        "model::{self as alternate, Event}",
    ] {
        let mut files = context("pub mod api;");
        files[1].text = format!("pub mod model; pub use {alias};");
        let findings = public_api::violations(&member, &files);
        assert!(
            findings
                .iter()
                .any(|finding| finding.0.contains("alternate")),
            "{alias}: {findings:?}"
        );
    }
}

#[test]
fn application_binary_only_declares_wiring_and_bootstrap_modules() {
    let member = json!({
        "workspace_root": "/ws",
        "workspace_members":["app"],
        "packages": [{
            "id":"app", "name":"tallyline-app",
            "manifest_path":"/ws/crates/context/Cargo.toml",
            "targets":[
                {"kind":["bin"], "name":"tallyline", "src_path":"/ws/crates/context/src/main.rs"},
                {"kind":["lib"], "src_path":"/ws/crates/context/src/lib.rs"}
            ]
        }]
    })
    .to_string();
    let main = include_str!("../../crates/app/src/main.rs");
    let mut files = [
        source("main.rs", main),
        source("lib.rs", "mod submission_controller;"),
    ];
    let findings = public_api::violations(&member, &files);
    assert!(findings.is_empty(), "{findings:?}");
    for (name, declaration) in [
        ("submission_controller", "mod submission_controller;"),
        ("other_wiring", "#[path = \"policy.rs\"] mod other_wiring;"),
        ("inline_wiring", "mod inline_wiring { pub fn decide() {} }"),
        ("state", "pub(crate) mod state;"),
    ] {
        files[0].text = format!("{main}\n{declaration}");
        let findings = public_api::violations(&member, &files);
        assert!(
            findings
                .iter()
                .any(|finding| finding.0.contains("src/main.rs") && finding.0.contains(name)),
            "{declaration}: {findings:?}"
        );
    }
}
