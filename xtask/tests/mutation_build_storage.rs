// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Real public mutation commands retain workspace tests with bounded build settings.

#![cfg(test)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("mutation-cli-{}-{unique}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn write(&self, relative: &str, contents: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn cargo(&self) -> Command {
        let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        command
            .current_dir(self.0.join("workspace"))
            .env("CARGO_TARGET_DIR", self.0.join("build"))
            .env("CARGO_BUILD_BUILD_DIR", self.0.join("build"))
            .env("CARGO_TERM_COLOR", "never")
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_PROFILE_DEV_DEBUG", "2")
            .env("CARGO_PROFILE_TEST_DEBUG", "2")
            .env("CARGO_INCREMENTAL", "1");
        command
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if std::thread::panicking() {
            use std::io::Write;
            writeln!(
                std::io::stderr(),
                "retained failed mutation CLI fixture: {}",
                self.0.display()
            )
            .unwrap();
            return;
        }
        fs::remove_dir_all(&self.0).expect("remove owned mutation CLI fixture");
    }
}

fn successful(command: &mut Command) -> Output {
    let output = command.output().expect("run real Cargo command");
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn write_cli(fixture: &Fixture) {
    fixture.write(
        "Cargo.toml",
        "[workspace]\nmembers = []\nresolver = \"3\"\n",
    );
    fixture.write(
        "workspace/Cargo.toml",
        "[workspace]\nmembers = [\"core\", \"probe\"]\nexclude = [\"cli\"]\nresolver = \"3\"\n",
    );
    fixture.write(
        "workspace/.cargo/config.toml",
        "[alias]\nxtask = \"run --manifest-path cli/Cargo.toml --bin mutation-cli --locked --quiet --\"\n",
    );
    let xtask = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dependency = serde_json::to_string(xtask.to_str().unwrap()).unwrap();
    let lock = fs::read_to_string(xtask.parent().unwrap().join("Cargo.lock")).unwrap();
    let packages = xtask::lockfile::parse(&lock).unwrap();
    let json_version = packages
        .iter()
        .find(|package| package.name == "serde_json")
        .expect("workspace locks serde_json")
        .version
        .as_str();
    fixture.write(
        "workspace/cli/Cargo.toml",
        &format!(
            r#"[workspace]
resolver = "3"

[package]
name = "mutation-cli"
version = "0.0.0"
edition = "2024"

[dependencies]
xtask = {{ path = {dependency} }}
serde_json = {{ version = "={json_version}", default-features = false, features = ["std", "arbitrary_precision"] }}

[[bin]]
name = "rustc-recorder"
path = "src/recorder.rs"
"#
        ),
    );
    fixture.write(
        "workspace/cli/src/main.rs",
        &fs::read_to_string(xtask.join("src/main.rs")).unwrap(),
    );
    fixture.write("workspace/cli/src/recorder.rs", RECORDER);
    fixture.write("workspace/cli/Cargo.lock", &lock);
}

fn write_probes(fixture: &Fixture) {
    for (directory, package, test) in [
        (
            "core",
            "tallyline-shared-kernel",
            "core_settings_are_preserved",
        ),
        ("probe", "adapter-probe", "workspace_settings_are_preserved"),
    ] {
        fixture.write(
            &format!("workspace/{directory}/Cargo.toml"),
            &format!("[package]\nname = \"{package}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n"),
        );
        let selected = if directory == "core" {
            "pub fn selected() -> bool { true }\npub fn chained(ready: bool, value: Option<()>) -> bool {\n    if ready\n        && let Some(()) = value\n    { true } else { false }\n}\n"
        } else {
            ""
        };
        let check = if directory == "core" {
            "assert!(super::selected());\nassert!(super::chained(true, Some(())));\nassert!(!super::chained(false, Some(())));\nassert!(!super::chained(true, None));\nassert!(!super::chained(false, None));"
        } else {
            ""
        };
        fixture.write(&format!("workspace/{directory}/src/lib.rs"), &format!(
            "{selected}\n#[cfg(test)]\nmod tests {{\n#[test]\nfn {test}() {{\n{check}\nassert!(cfg!(debug_assertions));\nlet root = std::env::var_os(\"MUTATION_PROBE_TESTS\").unwrap();\nstd::fs::write(std::path::Path::new(&root).join(\"{test}\"), \"passed\").unwrap();\n}}\n#[test]\n#[should_panic(expected = \"attempt to add with overflow\")]\nfn overflow_checks_are_preserved() {{\nlet _ = std::hint::black_box(u8::MAX) + 1;\n}}\n}}\n"));
    }
}

fn prepare_workspace(fixture: &Fixture) {
    write_cli(fixture);
    write_probes(fixture);
    for manifest in ["Cargo.toml", "cli/Cargo.toml"] {
        successful(fixture.cargo().args([
            "metadata",
            "--manifest-path",
            manifest,
            "--offline",
            "--format-version",
            "1",
        ]));
    }
    successful(fixture.cargo().args([
        "build",
        "--manifest-path",
        "cli/Cargo.toml",
        "--bins",
        "--locked",
        "--offline",
    ]));
}

const RECORDER: &str = r#"use std::env;
use std::fs;
use std::process::{Command, ExitCode};
fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let compiler = args.next().unwrap();
    let arguments: Vec<_> = args.collect();
    if let Some(directory) = env::var_os("MUTATION_PROBE_COMPILERS") {
        let record = arguments.iter().map(|arg| arg.to_string_lossy()).collect::<Vec<_>>().join("\n");
        fs::write(std::path::Path::new(&directory).join(format!("{}.args", std::process::id())), record).unwrap();
    }
    let status = Command::new(compiler).args(arguments).status().unwrap();
    ExitCode::from(u8::try_from(status.code().unwrap_or(1)).unwrap_or(1))
}
"#;

fn observed_command(fixture: &Fixture, label: &str) -> Command {
    let compilers = fixture.0.join(format!("{label}-compilers"));
    let tests = fixture.0.join(format!("{label}-tests"));
    fs::create_dir(&compilers).unwrap();
    fs::create_dir(&tests).unwrap();
    let recorder = fixture
        .0
        .join("build/debug")
        .join(format!("rustc-recorder{}", env::consts::EXE_SUFFIX));
    let mut command = fixture.cargo();
    command
        .env("RUSTC_WRAPPER", recorder)
        .env("MUTATION_PROBE_COMPILERS", compilers)
        .env("MUTATION_PROBE_TESTS", tests);
    command
}

fn assert_profile(args: &str, inherited: bool) {
    let debug = args.lines().filter_map(|arg| {
        let option = arg.strip_prefix("-C").unwrap_or(arg);
        option.strip_prefix("debuginfo=")
    });
    let mut found = false;
    for value in debug {
        assert_eq!(value, if inherited { "2" } else { "0" }, "{args}");
        found = true;
    }
    assert!(
        found || !inherited,
        "missing ordinary debug setting: {args}"
    );
    assert_eq!(args.contains("incremental="), inherited, "{args}");
}

fn assert_compiler_settings(fixture: &Fixture, label: &str, inherited: bool) {
    let expected = ["adapter_probe", "tallyline_shared_kernel"];
    let mut missing = BTreeSet::from(expected);
    for entry in fs::read_dir(fixture.0.join(format!("{label}-compilers"))).unwrap() {
        let args = fs::read_to_string(entry.unwrap().path()).unwrap();
        let name = args.lines().skip_while(|arg| *arg != "--crate-name").nth(1);
        assert!(
            !matches!(name, Some("xtask" | "mutation_cli" | "rustc_recorder")),
            "{label} rebuilt a fixture tool: {name:?}"
        );
        let is_test = args.lines().any(|arg| arg == "--test");
        if let Some(probe) = name.filter(|name| expected.contains(name)) {
            if is_test {
                missing.remove(probe);
            }
            assert_profile(&args, inherited);
        } else {
            assert!(!is_test, "unexpected {label} test crate: {name:?}");
        }
    }
    assert!(
        missing.is_empty(),
        "missing {label} test crates: {missing:?}"
    );
}

fn assert_tests_ran(fixture: &Fixture, label: &str) {
    for test in [
        "core_settings_are_preserved",
        "workspace_settings_are_preserved",
    ] {
        assert_eq!(
            fs::read_to_string(fixture.0.join(format!("{label}-tests/{test}"))).unwrap(),
            "passed"
        );
    }
}

#[test]
fn public_mutation_bounds_build_storage_and_preserves_workspace_test_semantics() {
    let fixture = Fixture::new();
    prepare_workspace(&fixture);
    successful(observed_command(&fixture, "ordinary").args([
        "test",
        "--package",
        "tallyline-shared-kernel",
        "--package",
        "adapter-probe",
        "--locked",
        "--offline",
    ]));
    assert_tests_ran(&fixture, "ordinary");
    assert_compiler_settings(&fixture, "ordinary", true);

    let result = successful(observed_command(&fixture, "mutation").args(["xtask", "mutation"]));
    assert!(String::from_utf8_lossy(&result.stderr).contains("core mutation score: 100.00%"));
    assert_tests_ran(&fixture, "mutation");
    assert_compiler_settings(&fixture, "mutation", false);
    campaign::assert_constructed_partitions(&fixture);
}

#[path = "mutation_build_storage/campaign.rs"]
mod campaign;

#[path = "mutation_build_storage/uncoded.rs"]
mod uncoded;
