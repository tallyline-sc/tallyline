# Design system

> **Doc type:** Living reference — partial egui adoption. Last reviewed: 2026-12-12.

Corrected 2026-12-12: [ADR-0005](../adr/0005-rust-and-egui.md) and O-112 retain the owner’s Tallyline decisions in egui. Start with [component acceptance](components.md#review-workflow-acceptance), [state and action rules](states.md#action-and-privacy-rules) and [rendered checks](tokens.md#rendered-checks). The earlier JavaFX mapping is historical. Each implementation checkpoint covers only the behaviours it measured.

The design system and product share the name **Tallyline** (D1, O-8). The trademark search remains open. The repository follows Claude Design system version `1791542897-a5d3` and screens canvas `1791541917-46e6`. See the [original brief](../prompts/design-system.md), [update](../prompts/design-system-update-2026-10.md), [correction](../prompts/design-system-update-2-2026-10.md) and [historical JavaFX handoff](../prompts/design-system-javafx-handoff.md). [ADR-0004](../adr/0004-design-system.md) records the design choices under O-83. [ADR-0005](../adr/0005-rust-and-egui.md) supersedes the toolkit-specific parts.

| File | What belongs there |
|---|---|
| [`tokens.md`](tokens.md) | DTCG sources, validation, sizing and rendered checks |
| [`states.md`](states.md) | Stable state identities, user actions, privacy boundaries and historical mapping |
| [`accessibility-report.md`](accessibility-report.md) | Historical measurements, current acceptance protocol and release statement template |
| [`components.md`](components.md) | Hash-bound supplied references, accepted overrides, component inventory and partial adoption status |

The Claude Design artifacts (system and screens canvas) are private references; the repository keeps no copy of them. A local export may sit in the gitignored `design-previews/`.

## Language and accessibility

[ADR-0016](../adr/0016-language-and-accessibility.md) makes R-UI-17 and R-UI-17a mandatory. Apply them together with R-L10N-1 to every view, including setup, errors, dialogs, offline help and the gallery. The current [catalogue](../../crates/ui/src/catalogue.rs) loads bundled [English JSON](../../crates/ui/messages/en.json). Runtime Fluent packs, full platform accessibility and release conformance remain to be demonstrated.

- Define the [component contract](components.md#component-contract) before implementing a new control. Use one set of production widgets for the app, gallery and test fixtures.
- Write complete Fluent messages for `en-GB` and `de-DE` together. Use [the same words and state changes](states.md#language-and-announcements) on screen and through assistive technology. Keep the game language independent of the UI.
- Check every state against the [display matrix](tokens.md#rendered-checks) and [acceptance protocol](accessibility-report.md#acceptance-protocol). Keep Dark, Light and High contrast, both densities and the stricter Tallyline thresholds.
- Record toolkit limitations with the affected versions, observable impact, accessible alternative, outstanding issue and retest condition. An upstream result cannot establish behaviour in Tallyline. Keep open requirements visible in the [release statement](accessibility-report.md#release-statement-template).

## egui rendition (ADR-0005)

Added 2026-10-12; implementation recreated 2026-11-01 for issue #32. [ADR-0005](../adr/0005-rust-and-egui.md) D6 keeps Tallyline and replaces its JavaFX CSS handoff by an egui rendition. The crate `tallyline-egui` v0.1.0 is in `crates/egui/`. Corrected 2026-11-01: it uses the eligible stable egui 0.37.0; the original recreation used 0.36.2.

**What the recreated crate provides:**
- resolved named colours for the dark, light and high-contrast themes;
- an egui `Style` mapping with theme, density and reduced-motion settings;
- the 156 named Material Symbols Rounded codepoints and nine compatible semantic state icons rendered from the exact approved subset;
- `IconButton`, `Chip`, `DeltaBadge`, `Field`, `Panel` and `Toast` widgets;
- a workspace test that checks the crate token snapshot against the DTCG source files.

**Not recreated yet:** standalone `Icon` and `Button` widgets, `TableCell`, the interactive gallery and snapshot example, in-cell editing, DetailStrip, and screenshot overlays.

The original crate's egui limitations and contrast results have not been revalidated for this recreation. The state names in [states.md](states.md) remain the source for future component work.

**Findings and what @greluc decided on 2026-10-12 (O-112):**
1. Generators stay outside the repository; generated token and icon code is committed with the crate.
2. Corrected 2026-11-03: the owner-delivered modified Material Symbols font is available and matches its historical approved SHA-256. It ships separately, with an exact upstream Apache licence and explicit modification notice; startup refuses changed bytes. The supplied 156-codepoint interface is restored as the symbols module, and nine existing state consumers keep their semantic API and contextual labels.
3. About 30 plain `//` comments and many undocumented public items conflict with the code-comment rule and `#![deny(missing_docs)]`. *Decided:* cleaned up before the import (D11).
4. The licence in `Cargo.toml` is a placeholder (MIT OR Apache-2.0); the project licence is GPL-3.0-or-later and every file needs the licence header. *Decided:* fixed before the import.
5. The recreated crate carries a versioned `design/tokens.json`; the workspace reconciliation test compares its base and theme documents with `ui/design-tokens/`.
6. The Java tools under `tools/design-system/` were removed on 2026-10-12 (Git history keeps them); an `xtask` task replaces them in M0.
7. D1 to D11 of O-83 stand unchanged for the egui rendition.
8. The crate is maintained in `crates/egui/`; public Rust items carry documentation and source headers.

`ui/design-tokens/` remains the source of truth for token values.

## Product artwork source qualification — 2026-11-03

Corrected 2026-11-03: the supplied `Tallyline-Design-System.zip` and `tallyline-egui.zip` are reference exports, not a replacement for accepted requirements or ADRs. Their SHA-256 identities, extracted concept-C geometry, durable SVG/PNG/ICO exports and licence terms are recorded in [branding/](../../branding/README.md). This is the approved Line selection of ADR-0004 §1/O-83, retained by O-112; an undecided caption in the export does not reopen it. The product name remains Tallyline; working-title and JavaFX language in the archives is historical.

The app uses the fixed dark-colour icon for native window identity in every theme. Debian launcher metadata and Windows shortcut/installed-programmes authoring use the same project artwork. The supplied AppShell reserves its header for navigation and actions and explicitly excludes a product logo; it receives none. Fan Kit artwork remains its coupled legal unit in the approved placements and is never used as product branding. No archive code or generators are executed. Native and rebuilt-package acceptance are recorded separately from source and headless contracts.
Corrected 2026-11-03: both archives are available. [Component adoption](components.md) records source identities, accepted overrides and remaining work. This foundation registers 20 type styles and five approved weights, corrects scrim alpha and existing widget geometry/semantic colours, and adopts exact numeric review presentation. The responsive top/sidebar-or-rail/content/status shell retains existing page commands, setup guards and global actions. The review table and specialised screen composition remain separate work; icon restoration is recorded below.

## Restored Material Symbols subset — 2026-11-03

The exact owner-approved 30,960-byte subset is restored under O-112, SHA-256 40c8c3a472c6978cedd5028194fa174b2c63edae4165f7686d88fbf174602234. NOTICE §2.13 and the adjacent [font modification notice](../../crates/ui/assets/fonts/material-symbols/NOTICE) distinguish historical artefact identity from unproved reproducible derivation and geometry equivalence. Version 2.975 metadata is an upstream comparison, not a latest-version claim or a newly selected font.

The icon family has no text fallback. The public symbols module retains the supplied 156 names; existing Icon state variants paint their named glyphs without changing text labels, accessibility or control hit areas. The font remains a separate shipped file; its typed loader validates its hash before registration. Automated egui checks inspect actual named state text shapes and compare glyph atlas areas with the missing-glyph box at 100, 125 and 150 percent. These contracts do not complete O-107: actual magnified legibility and native application acceptance remain open.

Corrected 2026-11-03: the supplied AppShell geometry is composed around the existing page/state/command seam, with a native title bar, ordinary keyboard navigation and explicit endpoint details. Actual drawn shell contracts cover the accepted minimum and double zoom across all three themes, including populated Manual inputs and Settings save actions; native text-size, operating-system scaling and Linux acceptance remain open. See [component adoption](components.md).
