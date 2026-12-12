# ADR-0014 — Explicit TLS configuration for each client

> **Doc type:** Decision record — Accepted. Last reviewed: 2026-12-12.

- **Status:** Accepted by @greluc on 2026-12-12 (O-148).
- **Scope:** Supersedes only the process-wide installation clause of [ADR-0006](0006-tls-provider-aws-lc-rs.md). Its provider selection, native-source controls, licence review and certificate policy still apply.

## Context

The UEX transport, release checker and local metadata client each construct a rustls configuration. A process default would simplify implicit builders. Its installation can fail if a dependency installs a default first, and a default alone cannot enforce the certificate verifier, redirects or credential scope. An explicit configuration removes startup ordering as a dependency. Its main risk is drift when a new client bypasses the policy.

## Decision

Every Tallyline application client that builds a TLS stack selects the AWS-LC provider explicitly with `ClientConfig::builder_with_provider`, uses safe default protocol versions, `rustls-platform-verifier` with that provider and no client certificate, and passes the completed configuration to reqwest (`rustls-no-provider`). Construction failure stops that client. Never install or depend on a process default, retry with a different backend, disable verification or fall back to plaintext.

Network authority stays with the destination rules in [02 §9](../plan/02-architecture.md). A verifier grants no permission to contact a host. The owned loopback service has a separate local transport policy. Building a TLS configuration there never authorises remote inference. Keep application credentials out of release and model requests.

## Shared acceptance checks

Review all constructors together on each transport, feature or dependency change. Start with [UEX](../../crates/adapter-uex/src/transport.rs), [release checks](../../crates/adapter-platform/src/releases.rs) and [local metadata](../../crates/adapter-vlm/src/local_metadata_client.rs). Inventory new direct and transitive HTTP/TLS paths. Compare the resolved target features and native inputs with [09](../plan/09-engineering-principles.md) and [10](../plan/10-supply-chain-security.md). Reject implicit providers, alternate roots, permissive verifiers and fallback clients.

For each shipping target, require evidence that construction works without a process default, that a different preinstalled default in an isolated test process cannot change the chosen provider, and that untrusted or wrong-host peers fail before application data is sent. Check the destination-specific redirect, proxy and credential rules independently. Keep these checks in the review and release checklist until automated. Source inspection alone does not establish a successful handshake or platform trust behaviour.

## References

The rustls [provider contract](https://docs.rs/rustls/0.23.46/rustls/crypto/struct.CryptoProvider.html) and [explicit builder](https://docs.rs/rustls/0.23.46/rustls/client/struct.ClientConfig.html#method.builder_with_provider) explain both construction paths. The original security analysis and Windows revocation traffic remain in ADR-0006.
