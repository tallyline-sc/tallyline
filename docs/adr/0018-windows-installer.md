# ADR-0018 — Windows installation and user PATH ownership

> **Doc type:** Decision record — Accepted. Last reviewed: 2026-12-20.

- **Decision.** @greluc approved the per-user MSI, the private helper, its Registry and notification access and the packaging-only compiler barrier on 2026-12-20.
- **Scope.** R-NF-2, R-NF-9, R-SEC-8 and R-DOC-3. This extends [ADR-0011](0011-source-compiled-wix-packaging.md) and grants one version-specific exception to [ADR-0015](0015-dependency-updates.md).

## Installation

The x64 MSI installs into `%LOCALAPPDATA%\Programs\Tallyline`. It registers a non-advertised Start menu shortcut, the installed-programmes icon and per-user component markers. Setup rejects a machine-wide installation. The app still has the [x64 CRT prerequisite](0009-visual-cpp-runtime-as-prerequisite.md). The ZIP has no PATH or Registry operations.

The UpgradeCode is `B8E64389-A01F-4C23-9F28-E77312875B38`. WiX supplies new product and package codes. A three-part version can replace the same or an older version. Downgrades fail. Removal of the predecessor follows installation initialisation inside the transaction. Only ordinary uninstall assigns the private cleanup paths for the product and its parent. Setup removes empty folders and leaves unrelated files alone. Keeping the two directories through replacement protects their ownership and inherited permissions during rollback.

Replacement applies only to a per-user installation for the same account. [Windows Installer requires the same installation context for a major upgrade](https://learn.microsoft.com/en-us/windows/win32/msi/major-upgrades). A machine-wide development installation remains separate even if its UpgradeCode matches.

## Ownership and recovery

Only the embedded [adapter](../../crates/msi-path/src/main.rs) invokes [msi-path-guard 0.1.0](https://github.com/greluc/msi-path-guard/tree/v0.1.0). It fixes the identity to `Tallyline` and uses the [transaction protocol](https://github.com/greluc/msi-path-guard/blob/v0.1.0/docs/msi-protocol.md). The [WiX actions](../../supply-chain/wix/path-guard.xml) run as the installing user. The helper is an MSI Binary stream. Neither the installed directory nor the portable archives contain it.

The helper borrows a unique pre-existing entry or prepends a missing one to `HKCU\Environment\Path`. Comparison uses the exact UTF-16 spelling. Repair can restore a missing entry. The incoming upgrade names the previous product when transferring ownership. Removal preserves borrowed entries and intervening edits. An ambiguous claim, unavailable transaction or disabled rollback blocks the change. The machine PATH stays untouched.

The local journal at `HKCU\Software\Tallyline-Installer\PathOwnership` can retain full before and after values, including private paths, after uninstall. It belongs to Windows Installer recovery and stays outside application data deletion, diagnostics and exports. Each reservation uses fresh OS randomness. A captured binding ties prepare, apply, commit and compensation to one invocation. Only the bounded environment notifications may fail without failing setup. A stopped process can leave a reservation. Follow the [interruption procedure](https://github.com/greluc/msi-path-guard/blob/v0.1.0/docs/msi-protocol.md#interruption-and-recovery) with the matching package identity. Never publish journal contents or invocation bindings.

## Build and verification

The owner waived the seven-day wait only for `msi-path-guard` **0.1.0**. Its dependencies and subsequent releases follow the ordinary policy. [Engineering controls](../plan/09-engineering-principles.md) record the Windows APIs and exit status. [Dependency pins](../dependency-pins.md#windows-installer-dependencies) record the reviewed archives.

The prebuilt packaging tool uses `msi` 0.11.1 to copy the linked package code from SummaryInformation into the private PATH property before signing. It reopens the file and rejects a mismatch. The approved `encoding_rs` 0.8.44 compiler barrier and the corresponding `core_detect` dependency are confined to this packaging chain outside the test graph. Neither ships in the application or its PATH helper.

Every ICE runs. ICE64 compares directory identifiers literally and cannot follow conditional cleanup properties. The [package checks](../packaging-spike.md#windows-installer-profile) verify the compiled bindings and accept only the two exact directory diagnostics together on that failure path. The [release checklist](../release-process.md#windows-installer-acceptance) requires independent native lifecycle evidence.
