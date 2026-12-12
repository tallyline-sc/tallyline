# Tallyline design system

> **Doc type:** Living reference — current. Last reviewed: 2026-12-12.

Tallyline helps a player check a terminal observation before releasing it to UEX. Start with the task, keep the current channel and sending mode visible and let the user deal with one decision at a time. The [design review and acceptance walkthrough](review.md) explain the priorities and the limits of the current desktop implementation.

For the egui implementation, see the [workflow checks](components.md#review-workflow-acceptance), [state and privacy rules](states.md#action-and-privacy-rules) and [rendered checks](tokens.md#rendered-checks). Each checkpoint covers the behaviours it measured. Native acceptance remains open.

## Explore locally

From the repository root run `cargo run --locked -p tallyline-ui --example design_system`. Open **`design-previews/index.html`** in a modern browser. Keep it in the checkout for the local fonts and artwork. No server, credentials, scripts, live requests or service writes are involved.

Select an example row and follow its explanation. Change theme or density, confirm the example price and compare a missing reference with an unreadable price. Then inspect colour roles, typography, spacing, controls, symbols and the state library. The preview uses fictitious observations. It illustrates the review pattern, including planned recognition states. Native egui behaviour is tested separately.

The [Rust example](../../crates/ui/examples/design_system/main.rs) reads the repository tokens, palette, symbols and state dictionary. In **Controls**, try the desktop's five sizes without changing your preferences. Output stays in the ignored preview directory. Run the example again after changing the system. Verify the page separately via `cargo test --locked -p tallyline-ui --example design_system`.

## Where to make changes

| Question | Authority |
|---|---|
| What must a person be able to do? | [Requirements, R-UI-1 to R-UI-19](../plan/01-requirements.md#review-ui-ui) and [owner decisions](../adr/0000-open-points.md) |
| Which colour, type or measurement applies? | [Tokens and maintenance](tokens.md) and [machine-readable source](../../ui/design-tokens/) |
| What does a state mean and what accompanies it? | [State language](states.md) and [dictionary](../../ui/design-tokens/states.json) |
| Which components are implemented? | [Component inventory](components.md), [native widgets](../../crates/egui/) and [desktop views](../../crates/ui/) |
| Which checks can be repeated? | [Accessibility report](accessibility-report.md) and [acceptance walkthrough](review.md#acceptance-walkthrough) |

## Scope and provenance

Corrected 2026-12-12. [ADR-0004](../adr/0004-design-system.md) and O-83 D1–D11 define the visual decisions. [ADR-0005](../adr/0005-rust-and-egui.md) D6 replaces the JavaFX mechanism. O-112 retains the system as the documented GPL-3.0-or-later Rust crate `tallyline-egui`. The maintained snapshot lives alongside its implementation. The import generators stay outside the repository. The local specimen only reads these sources. No design archive or generator runs in the app.

The private Claude Design references are system `1791542897-a5d3` and screens `1791541917-46e6`, based on the [brief](../prompts/design-system.md), [update](../prompts/design-system-update-2026-10.md) and [corrections](../prompts/design-system-update-2-2026-10.md). The [JavaFX handoff](../prompts/design-system-javafx-handoff.md) is historical. Tallyline is also the product name (O-8). The trademark search remains open.

## Product artwork source qualification — 2026-11-03

Corrected 2026-11-03: the supplied `Tallyline-Design-System.zip` and `tallyline-egui.zip` are reference exports, not a replacement for accepted requirements or ADRs. Their SHA-256 identities, extracted concept-C geometry, durable SVG/PNG/ICO exports and licence terms are recorded in [branding/](../../branding/README.md). This is the approved Line selection of ADR-0004 §1/O-83, retained by O-112; an undecided caption in the export does not reopen it. The product name remains Tallyline; working-title and JavaFX language in the archives is historical.

The app uses the fixed dark-colour icon for native window identity in every theme. Debian launcher metadata and Windows shortcut/installed-programmes authoring use the same project artwork. The supplied AppShell reserves its header for navigation and actions and explicitly excludes a product logo; it receives none. Fan Kit artwork remains its coupled legal unit in the approved placements and is never used as product branding. No archive code or generators are executed. Native and rebuilt-package acceptance are recorded separately from source and headless contracts.

Corrected 2026-11-03: both archives are available. [Component adoption](components.md) records source identities, accepted overrides and remaining work. This foundation registers 20 type styles and five approved faces, corrects scrim alpha and existing widget geometry/semantic colours, and adopts exact numeric review presentation. The responsive top/sidebar-or-rail/content/status shell retains existing page commands, setup guards and global actions. The [component inventory](components.md) distinguishes working manual controls from planned table and screenshot features.

## Restored Material Symbols subset — 2026-11-03

The exact owner-approved 30,960-byte subset is restored under O-112, SHA-256 40c8c3a472c6978cedd5028194fa174b2c63edae4165f7686d88fbf174602234. NOTICE §2.13 and the adjacent [font modification notice](../../crates/ui/assets/fonts/material-symbols/NOTICE) distinguish historical artefact identity from unproved reproducible derivation and geometry equivalence. Version 2.975 metadata is an upstream comparison, not a latest-version claim or a newly selected font.

The icon family has no text fallback. The public symbols module retains the supplied 156 names; existing Icon state variants paint their named glyphs without changing text labels, accessibility or control hit areas. The font remains a separate shipped file; its typed loader validates its hash before registration. Automated egui checks inspect actual named state text shapes and compare glyph atlas areas with the missing-glyph box at 100, 125 and 150 percent. These contracts do not complete O-107: actual magnified legibility and native application acceptance remain open.

Corrected 2026-11-03: the supplied AppShell geometry is composed around the existing page/state/command seam, with a native title bar, ordinary keyboard navigation and explicit endpoint details. Actual drawn shell contracts cover the accepted minimum and double zoom across all three themes, including populated Manual inputs and Settings save actions; native text-size, operating-system scaling and Linux acceptance remain open. See [component adoption](components.md).
