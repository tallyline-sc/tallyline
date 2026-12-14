// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! API boundaries and directed imports of production modules in the Cargo workspace.

use serde_json::json;
use xtask::guard::SourceFile;
use xtask::{module_cycles, public_api};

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

#[test]
fn nested_alias_and_direct_import_report_the_cycle_in_dependency_order() {
    let member = metadata("tallyline-game");
    let mut files = [
        source("lib.rs", "mod alpha; mod beta; mod gamma;"),
        source("alpha.rs", "use crate::{beta::{Item as Value}};"),
        source("beta.rs", "use crate::gamma; pub struct Item;"),
        source("gamma.rs", "use crate::alpha as first;"),
    ];
    let findings = module_cycles::violations(&member, &files);
    assert_eq!(findings.len(), 1);
    assert!(findings[0].0.contains("tallyline-game"));
    assert!(findings[0].0.contains("alpha -> beta -> gamma -> alpha"));
    files[3] = source("gamma.rs", "pub(crate) use crate::alpha as first;");
    assert!(module_cycles::violations(&member, &files).is_empty());
}

#[test]
fn explicit_relative_imports_resolve_from_the_declaring_module_even_in_a_group() {
    let member = metadata("tallyline-game");
    let mut files = [
        source("lib.rs", "mod shop; mod ledger;"),
        source("shop.rs", "mod screen;"),
        source(
            "shop/screen.rs",
            "use super::super::{ledger::{self as book, Entry}}; pub struct Panel;",
        ),
        source(
            "ledger.rs",
            "use self::detail::Cell; pub struct Entry; mod detail;",
        ),
        source(
            "ledger/detail.rs",
            "use super::super::shop::screen::Panel; pub struct Cell;",
        ),
    ];
    let mut absolute = files.clone();
    absolute[2].text = "use crate::ledger::Entry; pub struct Panel;".to_owned();
    absolute[3].text = "use crate::ledger::detail::Cell; pub struct Entry; mod detail;".to_owned();
    absolute[4].text = "use crate::shop::screen::Panel; pub struct Cell;".to_owned();
    let expected = module_cycles::violations(&member, &absolute);
    assert_eq!(expected.len(), 1, "{expected:?}");
    assert!(
        expected[0]
            .0
            .contains("ledger -> ledger::detail -> shop::screen -> ledger"),
        "{expected:?}"
    );
    assert_eq!(module_cycles::violations(&member, &files), expected);
    files[4].text = "use other::shop::screen::Panel; pub struct Cell;".to_owned();
    assert!(module_cycles::violations(&member, &files).is_empty());
}

#[test]
fn relative_imports_stay_in_their_branch_and_ignore_reexports_and_test_code() {
    let member = metadata("tallyline-game");
    let mut files = [
        source("lib.rs", "mod entry; mod shop { mod entry; mod prices; }"),
        source(
            "entry.rs",
            "use self::nested::Top; mod nested { pub struct Top; }",
        ),
        source("shop/entry.rs", "use super::prices::*; pub struct Row;"),
        source(
            "shop/prices.rs",
            "#[cfg(test)] use super::entry::Row; pub(crate) use super::entry as other;",
        ),
    ];
    assert!(module_cycles::violations(&member, &files).is_empty());
    files[3].text = "use super::entry::{self as items, Row};".to_owned();
    let findings = module_cycles::violations(&member, &files);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(
        findings[0]
            .0
            .contains("shop::entry -> shop::prices -> shop::entry"),
        "{findings:?}"
    );
}

#[test]
fn relative_import_from_a_child_can_reach_a_declared_root_type() {
    let files = [
        source(
            "lib.rs",
            "use self::entry::Value; mod entry; pub struct Root(Value);",
        ),
        source("entry.rs", "use super::Root; pub struct Value(Box<Root>);"),
    ];
    let findings = module_cycles::violations(&metadata("tallyline-game"), &files);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(
        findings[0].0.contains("crate -> entry -> crate"),
        "{findings:?}"
    );
}

#[test]
fn targets_follow_inline_modules_directory_roots_and_explicit_paths_without_test_edges() {
    let member = metadata("tallyline-game");
    let mut files = [
        source(
            "lib.rs",
            "mod left { pub mod node; } mod right; #[cfg(test)] mod tests;",
        ),
        source("left/node.rs", "use crate::right::note::{self, Contents};"),
        source("right/mod.rs", r#"#[path = "data.rs"] mod note;"#),
        source(
            "right/data.rs",
            "pub struct Contents; #[cfg(test)] use crate::left::node::*;",
        ),
        source("unused.rs", "use crate::right::note::Contents;"),
    ];
    let findings = module_cycles::violations(&member, &files);
    assert!(findings.is_empty(), "{findings:?}");
    files[3].text = "use crate::left::node::*; pub struct Contents;".to_owned();
    let findings = module_cycles::violations(&member, &files);
    assert_eq!(findings.len(), 1);
    assert!(
        findings[0]
            .0
            .contains("left::node -> right::note -> left::node"),
        "{findings:?}"
    );
}

#[test]
fn explicit_modules_resolve_parent_directories_and_ignore_test_only_files() {
    let member = metadata("tallyline-game");
    let mut files = [
        source("lib.rs", "mod parent; mod other;"),
        source(
            "parent/mod.rs",
            r#"#[path = "../shared.rs"] pub mod nested;"#,
        ),
        source("shared.rs", "use crate::other;"),
        source("other.rs", "#![cfg(test)] use crate::parent::nested;"),
    ];
    let findings = module_cycles::violations(&member, &files);
    assert!(findings.is_empty(), "{findings:?}");
    files[3].text = "use crate::parent::nested;".to_owned();
    let findings = module_cycles::violations(&member, &files);
    assert!(
        findings
            .iter()
            .any(|finding| finding.0.contains("other -> parent::nested -> other")),
        "{findings:?}"
    );
    files[1].text = r#"#[path = "../../../../../outside.rs"] mod nested;"#.to_owned();
    let findings = module_cycles::violations(&member, &files);
    assert!(!findings.is_empty());
}

#[test]
fn import_of_target_root_type_closes_a_cycle_without_following_reexports() {
    let member = metadata("tallyline-game");
    let mut files = [
        source(
            "lib.rs",
            "use crate::item::Value; mod item; pub struct Root(Value);",
        ),
        source("item.rs", "use crate::Root; pub struct Value(Box<Root>);"),
    ];
    let findings = module_cycles::violations(&member, &files);
    assert!(
        findings
            .iter()
            .any(|finding| finding.0.contains("crate -> item -> crate")),
        "{findings:?}"
    );
    files[0].text =
        "use crate::item::Value; mod item; mod types { pub struct Root; } pub use types::Root;"
            .to_owned();
    assert!(module_cycles::violations(&member, &files).is_empty());
}

#[test]
fn separate_targets_reject_recursive_or_ambiguous_sources_and_keep_distinct_graphs() {
    let mut member: serde_json::Value = serde_json::from_str(&metadata("tallyline-game")).unwrap();
    member["packages"][0]["targets"][1] =
        json!({"kind":["bin"], "src_path":"/ws/crates/context/src/main.rs"});
    let member = member.to_string();
    let mut files = vec![
        source("lib.rs", "mod item; mod nested {pub struct Flag;}"),
        source("item.rs", "use crate::nested::Flag; pub struct Item;"),
        source("main.rs", "mod nested; mod item {pub struct Item;}"),
        source("nested.rs", "use crate::item::Item;"),
    ];
    let findings = module_cycles::violations(&member, &files);
    assert!(findings.is_empty(), "{findings:?}");
    files.push(source("item/mod.rs", ""));
    let findings = module_cycles::violations(&member, &files);
    assert!(
        findings
            .iter()
            .any(|finding| finding.0.contains("ambiguous module item")),
        "{findings:?}"
    );
    files.pop();
    files[1].text = r#"#[path = "lib.rs"] mod repeated;"#.to_owned();
    let findings = module_cycles::violations(&member, &files);
    assert!(
        findings
            .iter()
            .any(|finding| finding.0.contains("recursive module source")),
        "{findings:?}"
    );
}
