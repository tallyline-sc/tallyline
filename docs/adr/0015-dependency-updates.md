# ADR-0015 — Routine dependency updates

> **Doc type:** Decision record — Accepted. Last reviewed: 2026-12-12.

The owner accepted this decision on 12 December 2026. It supersedes the cargo-vet provisions of [ADR-0005 D8](0005-rust-and-egui.md) and [ADR-0006](0006-tls-provider-aws-lc-rs.md), and recurring third-party source review requirements in the plan.

## Decision

Remove cargo-vet from the project workflow and retire the audit store, exemptions and publisher bindings. Updating a package no longer requires reading its source, tracking its maintainers or asking for approval for each version, checksum or release day.

Select stable, non-yanked versions after seven days. Security fixes qualify immediately. Keep registry restrictions, lockfile checksums, regenerated vendor hashes, SHA-pinned tools and actions, build-code inventory, licence checks, vulnerability scans and tests. Update fingerprints alongside the selected inputs. Keep the vendor hash commit separate in the same pull request.

A version change within an existing native scope may refresh identifiers and fingerprints. A new native library, broader platform access, new project FFI or a change to approved unsafe code still needs the applicable decision under [09 §3](../plan/09-engineering-principles.md). Changes to licence obligations and network access remain subject to their own controls.

## Consequences

The previous workflow repeatedly delayed routine updates for publisher changes. Automated checks can detect altered inputs and reported vulnerabilities. They cannot establish that a correctly published package is benign. Restrict build privileges and network access, and investigate unexpected capability changes or security findings.
