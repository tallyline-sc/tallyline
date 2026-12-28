# Development and verification

> **Doc type:** Living reference — current. Last reviewed: 2026-12-28.

For shared work with P4KX, Spurwerk, AnotherCrewLink and [Flieder UI](https://github.com/greluc/flieder), start with this checklist and apply the project-specific checks in the right column.

| Area | Common check | Tallyline evidence and additional rules |
|---|---|---|
| Agent instructions | Start at `AGENTS.md`. Link one maintained policy and identify approval boundaries. | [CLAUDE.md](../CLAUDE.md) imports [AGENTS.md](../AGENTS.md) and retains the project-specific licence, privacy and Fan Kit rules. Obtain explicit permission for external writes and changes to protected decisions. |
| Rust | Read the [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html) for each task. Exclude Chrome-specific rules. Pin the toolchain and use locked builds. | [Rust 1.100.1](../rust-toolchain.toml), [edition 2024 and egui 0.38.1](../Cargo.toml). Keep stricter comment, lint and native-scope rules. |
| Documentation | Link design, accessibility, decisions and contribution guidance from a maintained index. | [Documentation](README.md), [owner decisions](adr/0000-open-points.md) and [contributions](../CONTRIBUTING.md) retain British English, review dates, requirement traceability, DCO and CLA. |
| Build and test | Run format, Clippy, rustdoc and tests with a local entry point and the same platform checks in CI. | [`cargo xtask check`](../xtask/README.md) and [Windows and Linux checks](../.github/workflows/ci.yml) keep architecture and supply-chain checks and the 85% core line coverage floor. [Mutation checks](../.github/workflows/mutation.yml) retain their separate 100% floor for viable mutants. |
| Workflow integrity | Pin actions by full commit, limit permissions and verify source, licence and advisory results. | Keep [repository gates](../.github/workflows/repository-gates.yml), [secret scanning](../.github/workflows/secret-scan.yml), [advisories](../.github/workflows/advisories.yml) and [public UEX contract checks](../.github/workflows/api-contract-drift.yml) separate. Keep LFS downloads disabled in CI. |

## Design changes

Follow the [implementation order](design-system/shared-components.md#implementation-order) for every UI change. Check Flieder UI first and extend its tested public API there when necessary. In the [UI review](../.github/PULL_REQUEST_TEMPLATE.md#ui-if-affected), identify the library API and test evidence, the qualifying version or pending release, and the Tallyline workflow to verify. Existing widgets in this checkout are migration inputs. A local copy or override cannot substitute for an eligible release.

Read the [Flieder UI integration plan](design-system/shared-components.md), [component contract](design-system/components.md#component-contract) and [accessibility protocol](design-system/accessibility-report.md#acceptance-protocol). Keep the [source tokens](../ui/design-tokens/), [resolved colours](../crates/egui/src/tokens.rs) and [snapshot](../crates/egui/design/tokens.json) in sync. Reuse the enhanced contrast requirements for both brightnesses.

After [isolating the build outputs](../xtask/README.md#external-workspace-outputs), use the focused checks below before the full gate.

```powershell
cargo test --locked -p tallyline-egui
cargo test --locked -p tallyline-ui --example design_system --test design_system
cargo test --locked -p xtask tallyline_egui_tokens_match_the_design_system_sources
cargo xtask check
```

[Open the offline previews](design-system/README.md#browser-previews) to inspect the four Sky modes. Repeat native interactions in the [widget gallery](design-system/README.md#native-widgets) and the application when changing the desktop. Use synthetic data. Report host, toolkit version, tested combinations and outstanding evidence in the [review record](../.github/PULL_REQUEST_TEMPLATE.md).
