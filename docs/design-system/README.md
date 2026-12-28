# Tallyline design system

> **Doc type:** Living reference — current. Last reviewed: 2026-12-28.

Tallyline helps a player check a terminal observation before releasing it to UEX. Start with the task, keep the current channel and sending mode visible and let the user deal with one decision at a time. The [design review and acceptance walkthrough](review.md) explain the priorities and the limits of the current desktop implementation.

For the egui implementation, see the [workflow checks](components.md#review-workflow-acceptance), [state and privacy rules](states.md#action-and-privacy-rules) and [rendered checks](tokens.md#rendered-checks). Each checkpoint covers the behaviours it measured. Native acceptance remains open.

[ADR-0019](../adr/0019-shared-egui.md) requires four modes and [Flieder UI first](shared-components.md#implementation-order) for all new or changed UI components and behaviour, even for one consumer. Preserve Tallyline Sky and distinguish the browser previews from the desktop. See [development and verification](../development.md) for local and CI checks.

## Explore locally

### Native widgets

Run `cargo run --offline --locked -p tallyline-ui --example widget_gallery` from a checkout with the dependencies cached. The [native gallery](../../crates/ui/examples/widget_gallery/main.rs) reads the bundled fonts and uses synthetic data. Language, theme, spacing and scale apply only to this window.

- Edit the example price and press Enter. Select **Pause local saves** before editing to inspect a pending save. Clear it to continue. Press F8 to reach the next decision and Enter to inspect it. The dialogue starts on **Cancel**. When an approval is saved, focus moves to the next open decision unless you have already moved it.
- Compare a major change with **Outdated reference**. The second example has a small difference, a 16-day-old reference and an empty status. The age and difference remain visible.
- Try **After restart**, **Partial acceptance** and **Withdraw a row**. Selecting a row leaves the decision open. A queue command ends in a local preview and focuses **Reset example**. The gallery has no submission worker, credential store or network client.
- Choose **Compare screenshots** to review two synthetic pages. The example distinguishes a gap between pages, a partial card, an unobserved commodity already in the Draft and a price listed only on the opposite side. Compare the unconfirmed stock and price on each page. The second page has zero stock and competing prices. All findings are read-only.
- **Reset example** and switching examples discard pending edits and approvals. Run `cargo test --offline --locked -p tallyline-ui --test widget_gallery` to exercise the [same views](../../crates/ui/tests/widget_gallery.rs) with the bundled fonts.

### Browser previews

From the repository root run `cargo run --locked -p tallyline-ui --example design_system`. Open **`design-previews/index.html`** in a modern browser. Keep it in the checkout for the local fonts and artwork. No server, credentials, scripts, live requests or service writes are involved.

Choose **Light high contrast** in either browser preview to inspect the opaque light palette. In the main preview, **System** follows browser reports of a light colour scheme and a request for more contrast. A manual selection wins. The native gallery and desktop currently offer Dark, Light and Dark high contrast, labelled **High contrast**. Select an example row and follow its explanation. Change theme or density, confirm the example price and compare a missing reference with an unreadable price. Then inspect colour roles, typography, spacing, controls, symbols and the state library. The preview uses fictitious observations. It illustrates the review pattern, including planned recognition states. Native egui behaviour is tested separately.

The same command writes **`design-previews/tabler/index.html`**. Open it to compare the previous Material Symbols with the adopted outlines. Only this local comparison uses the archived icon font. The reference for the desktop is the main page at `design-previews/index.html`.

The [Rust example](../../crates/ui/examples/design_system/main.rs) reads the repository tokens, palette, symbols and state dictionary. In **Controls**, try the desktop’s six sizes without changing your preferences. Output stays in the ignored preview directory. Run the example again after changing the system. Verify the page separately via `cargo test --locked -p tallyline-ui --example design_system`.

## Language and accessibility

[ADR-0016](../adr/0016-language-and-accessibility.md) makes R-UI-17 and R-UI-17a mandatory. Apply them together with R-L10N-1 to every view, including setup, errors, dialogs, offline help and the gallery. The desktop [catalogue](../../crates/ui/src/catalogue.rs) embeds [British English and German Fluent packs](../../crates/ui/languages/). Use [Settings → Language](../user/languages-and-accessibility.md#choose-the-interface-language) to compare the two. In the browser preview, open **Controls** to switch the welcome example between both languages. The surrounding guidance uses English. Check translations and keyboard behaviour in the app.

- Define the [component contract](components.md#component-contract) before implementing a new control. Use one set of production widgets for the app, gallery and test fixtures.
- Write complete Fluent messages for `en-GB` and `de-DE` together. Use [the same words and state changes](states.md#language-and-announcements) on screen and through assistive technology. Keep the game language independent of the UI.
- Check every state against the [display matrix](tokens.md#rendered-checks) and [acceptance protocol](accessibility-report.md#acceptance-protocol). Cover all four modes, both densities and the stricter Tallyline thresholds. Record the missing native mode separately.
- Record toolkit limitations with the affected versions, observable impact, accessible alternative, outstanding issue and retest condition. An upstream result cannot establish behaviour in Tallyline. Keep open requirements visible in the [release statement](accessibility-report.md#release-statement-template).

**Text and controls** scales the interface from 80% to 200% in six steps, with 100% as the default. Platform text scaling, native accessibility, user-installed packs, live reload and the production widget gallery still need the [acceptance protocol](accessibility-report.md#acceptance-protocol).

## Where to make changes

| Question | Authority |
|---|---|
| What must a person be able to do? | [Requirements, R-UI-1 to R-UI-19](../plan/01-requirements.md#review-ui-ui) and [owner decisions](../adr/0000-open-points.md) |
| Which colour, type or measurement applies? | [Tokens and maintenance](tokens.md) and [machine-readable source](../../ui/design-tokens/) |
| What does a state mean and what accompanies it? | [State language](states.md) and [dictionary](../../ui/design-tokens/states.json) |
| Which symbol belongs here? | [Interface icons](tokens.md#interface-icons), [state assignments](../../ui/design-tokens/states.json) and [navigation](../../ui/design-tokens/navigation.csv) |
| Which components are implemented? | [Component inventory](components.md), [native widgets](../../crates/egui/) and [desktop views](../../crates/ui/) |
| Which checks can be repeated? | [Accessibility report](accessibility-report.md), [release statement template](accessibility-report.md#release-statement-template) and [acceptance walkthrough](review.md#acceptance-walkthrough) |

## Scope and provenance

Corrected 2026-12-12. [ADR-0004](../adr/0004-design-system.md) and O-83 D1–D11 record the original visual decisions. [ADR-0017](../adr/0017-tabler-outline-icons.md) supersedes D6 and the icon-font part of O-112. [ADR-0005](../adr/0005-rust-and-egui.md) D6 replaces the JavaFX mechanism. O-112 retains the system as the documented GPL-3.0-or-later Rust crate `tallyline-egui`. The maintained snapshot lives alongside its implementation. The import generators stay outside the repository. The local specimen only reads these sources. No design archive or generator runs in the app.

The private Claude Design references are system `1791542897-a5d3` and screens `1791541917-46e6`, based on the [brief](../prompts/design-system.md), [update](../prompts/design-system-update-2026-10.md) and [corrections](../prompts/design-system-update-2-2026-10.md). The [JavaFX handoff](../prompts/design-system-javafx-handoff.md) is historical. Tallyline is also the product name (O-8). The trademark search remains open.

## Product artwork source qualification — 2026-11-03

Corrected 2026-11-03: the supplied `Tallyline-Design-System.zip` and `tallyline-egui.zip` are reference exports, not a replacement for accepted requirements or ADRs. Their SHA-256 identities, extracted concept-C geometry, durable SVG/PNG/ICO exports and licence terms are recorded in [branding/](../../branding/README.md). This is the approved Line selection of ADR-0004 §1/O-83, retained by O-112; an undecided caption in the export does not reopen it. The product name remains Tallyline; working-title and JavaFX language in the archives is historical.

The app uses the fixed dark-colour icon for native window identity in every theme. Debian launcher metadata and Windows shortcut/installed-programmes authoring use the same project artwork. The supplied AppShell reserves its header for navigation and actions and explicitly excludes a product logo; it receives none. Fan Kit artwork remains its coupled legal unit in the approved placements and is never used as product branding. No archive code or generators are executed. Native and rebuilt-package acceptance are recorded separately from source and headless contracts.

Corrected 2026-11-03: both archives are available. [Component adoption](components.md) records source identities, accepted overrides and remaining work. This foundation registers 20 type styles and five approved faces, corrects scrim alpha and existing widget geometry/semantic colours, and adopts exact numeric review presentation. The responsive top/sidebar-or-rail/content/status shell retains existing page commands, setup guards and global actions. The [component inventory](components.md) distinguishes working manual controls from planned table and screenshot features.

## Outline icons

Updated 2026-12-13 (O-151). The desktop and offline preview use 197 Tabler Icons 3.58.0 outlines and Tallyline’s `gamepad-off`. Open **Icons** in the [preview](#explore-locally) to compare shapes. Open **State library** to read each label and its meaning. For example, `eye-question` asks for a reading check, `alert-octagon` flags a major change and `database-question` identifies a missing reference. Use the [catalogue](../../crates/egui/src/symbols.rs) and [icon rules](tokens.md#interface-icons) for new examples. No icon font is required. The text faces are IBM Plex Sans 3.006 and JetBrains Mono NL 2.304.

## Desktop shell

Corrected 2026-11-03: the supplied AppShell geometry is composed around the existing page/state/command seam, with a native title bar, ordinary keyboard navigation and explicit endpoint details. Actual drawn shell contracts cover the accepted minimum and double zoom across all three themes, including populated Manual inputs and Settings save actions; native text-size, operating-system scaling and Linux acceptance remain open. See [component adoption](components.md).
