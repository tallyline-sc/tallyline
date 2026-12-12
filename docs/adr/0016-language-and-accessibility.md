# ADR-0016 — Language packs and accessible desktop workflows

> **Doc type:** Decision record — Accepted. Last reviewed: 2026-12-12.

The owner requested Spurwerk’s internationalisation and accessibility rules on 12 December 2026. This decision replaces the optional screen-reader scope of [ADR-0005 D5](0005-rust-and-egui.md) and O-111 and the English-only UI baseline of R-L10N-1. It applies to Windows and Linux, including each ARM64 port when delivered. It leaves the three Tallyline themes, artwork and prescribed English legal notices intact.

## Language at the point of use

Use the [Fluent format](https://projectfluent.org/fluent/guide/). Bundle complete `en-GB` and `de-DE` packs. The English catalogue defines the contract. Give each message a typed ID and a translator comment explaining its location, meaning and variables. Keep the ID for a spelling correction. Change it when the meaning changes. Update both languages together. Give translators whole messages with named parameters, plural forms and selectors. Keep labels, accessible names, help, validation, notifications and descriptions of control states in that contract.

Use the saved choice, then a supported system preference, then British English. Resolve every message from a user override, the bundled pack of that tag, each declared parent in order, and finally the protected English source. A regional pack can override just one term. Reject cycles. Missing or invalid messages use the next usable entry. Never display a key. Report completion against the source before fallback. Change language or reload an edited pack in place without losing focus, a pending edit, row selection or queue state.

Apply regional conventions to presentation of quantities, decimal separators, dates and times. Join values and units with a non-breaking space where appropriate. Preserve identifiers, amounts, precision, timestamp instants, UEX request values and diagnostic codes. Do not reinterpret a pending decimal edit on switching language. Reject ambiguous input visibly. UI language never chooses a Star Citizen language file, a terminal anchor or an OCR model. The Fan Kit logo, its name and both notices come from the trusted bundle in every locale.

## Local language packs

A language lives in `languages/<BCP47-tag>/` with a `language.toml` manifest and one UTF-8 Fluent Syntax 1.0 file (`.ftl`) per area. Record schema and pack versions, matching tag, native and English names, parents, number and date/time conventions, optional licence information and credits, and any font selection. A named local system font or a size-limited pack font can cover missing glyphs. Document script coverage. Test shaping and fallback with the actual renderer. Warn on right-to-left content until bidirectional layout and editing work. Withhold official support for unverified scripts.

The exported project template includes the `GPL-3.0-or-later` SPDX expression and licence text. For bundled packs and contributions to Tallyline, record the project licence for translations in the manifest and retain each supplied font’s own SPDX expression and licence text. Apply the project’s font and redistribution rules before accepting font files. Keep these contribution checks separate from local pack validation.

Users can export the commented source, manifest skeleton and licence, validate edits with file and line diagnostics, install or update from a chosen directory or ZIP, explicitly reload and remove a user pack. Keep the bundled copy read-only. Work offline without a compiler, account or translation service. The [guide](../user/languages-and-accessibility.md) covers sharing and contribution. Only packs, localised help and designated fixtures have language-specific exceptions to the repository English check.

Treat directories, archives, fonts and Fluent expressions as untrusted. Enforce limits on bytes read and expanded, expansion ratio, entries, individual files, messages, strings, nesting, references, evaluation work and rendered output before allocation or use. Validate UTF-8, canonical tags, path containment, archive paths and duplicate names on both filesystems. Reject links, device names, collisions and recursive fallback or message graphs. Stage and verify the whole replacement before switching. Keep the previous pack on failure. Provide recovery with bundled English independent of overrides. Fuzz the loader and exercise malformed, oversized, recursive and interrupted installs.

Packs supply text and presentation data only. Keep actions, shortcuts, destinations, permissions, confirmation rules, colours and validation logic under application control. Never run pack code, load remote content or pass credentials to formatters. Expose only registered formatting functions and plain text. Critical actions retain independent trusted cues and their actual destination, action and row count. Never let a user translation hide a pending or ambiguous upload, substitute an address or authorise a send.

## Accessible by construction

Apply [WCAG 2.2 AA](https://www.w3.org/TR/WCAG22/) using [WCAG2ICT](https://www.w3.org/TR/wcag2ict-22/) and the applicable provisions of [EN 301 549 V4.1.1](https://www.etsi.org/deliver/etsi_en/301500_301599/301549/04.01.01_60/en_301549v040101p.pdf). Cover generic requirements, desktop software, documentation and support in clauses 5, 11 and 12. Apply clauses 9 and 10 to web content and generated documents where applicable. These are engineering targets. Record test scope, gaps and evidence before making any conformance statement.

Use AccessKit to expose names, roles, values, units, relationships, states, actions and focus via Windows UI Automation and Linux AT-SPI. Keep the visible label in the accessible name. Provide keyboard and structured alternatives for drawing, dragging, cropping, selecting corners and checking image-derived values. A screen-reader user must be able to identify a row, edit the price, understand a warning, reject a reading and follow the outcome of an explicit submission. Protect masked secrets in the accessibility tree. Announce meaningful state transitions once without moving focus. Keep the reason, affected row and next action available afterwards.

Offer configurable shortcuts and an 80–200% UI scale. Respect platform text scaling alongside the app scale, reported high contrast and reduced motion. Provide explicit controls when a platform cannot report preferences. Keep key actions reachable at the documented minimum window size, including longer translations and magnified text. Apply the [component rules](../design-system/components.md) to all controls.

## Acceptance and current gaps

M1 requires complete catalogues, pack operations, typed-ID checks, keyboard operation and automated accessibility-tree tests from the first UI. From M1, `cargo xtask check` must parse both bundled packs, reject duplicate, missing, obsolete and unused IDs, verify typed references against `en-GB`, check source comments and matching variables, and enforce the protected Fan Kit text. Test regional formatting and fallback separately. Test each language, including deliberately long strings, missing fonts, zoom, focus restoration and offline failure. Exercise safe local fixtures and never send a live report in these tests.

For each release follow the [accessibility protocol](../design-system/accessibility-report.md). Publish a statement covering tested and untested combinations. Run Narrator and NVDA on Windows and Orca on Linux with available testers. Absence of testers leaves a named gap. Before 1.0 require usability tests with users including people who rely on assistive technology. A passing tree test alone cannot establish native usability.

The current [English JSON catalogue](../../crates/ui/src/catalogue.rs) does not satisfy this decision. The Fluent migration, pack tools, production accessibility integration and native acceptance remain open. Track these in the [roadmap](../plan/04-roadmap.md). [Spurwerk sources and adaptations](../plan-reference-review.md) explain the scope.
