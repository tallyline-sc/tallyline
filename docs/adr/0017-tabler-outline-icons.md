# ADR-0017 — Tabler outline icons for the desktop and design system

> **Doc type:** Decision record — Accepted. Three-mode display matrix superseded by [ADR-0019](0019-shared-egui.md) (2026-12-28). Last reviewed: 2026-12-28.

- **Status:** Accepted by @greluc on 2026-12-12 ([O-151](0000-open-points.md)). The owner selected the 3.58.0 artwork on 2026-12-13.
- **Supersedes:** The interface icon choice in [ADR-0004](0004-design-system.md) §1 D6 and §5, O-83 D6 and the desktop icon-font exception in O-112. [ADR-0005](0005-rust-and-egui.md) D6 continues to govern the egui implementation.

## Context

A player needs to tell a reading that needs checking from a major price change or a missing reference. The same artwork can also mean different things in navigation and in a table. In particular, Help and a request to check a reading shared a symbol. The [earlier measurements](../design-system/accessibility-report.md#icon-feature-width) found thin features in small filled icons. They did not measure the new artwork.

## Decision

Use **Tabler Icons 3.58.0**, outline style. The [local sprite](../../crates/egui/assets/tabler.svg) collects 197 original outlines from the [pinned release](https://github.com/tabler/tabler-icons/tree/v3.58.0/icons/outline). Include its [MIT licence](../../crates/egui/assets/LICENSE). Tallyline supplies [`gamepad-off`](../../crates/egui/assets/gamepad-off.svg) under GPL-3.0-or-later for the closed game. The two sources make one catalogue of 198 symbols.

- Keep [state IDs](../../ui/design-tokens/states.json) and [navigation actions](../../ui/design-tokens/navigation.csv) independent of artwork. Use their contextual assignments. [The migration table](../../ui/design-tokens/icon-mapping.csv) relates the 156 previous names to base replacements. A context can require a different symbol.
- The [shared renderer](../../crates/egui/src/symbols.rs) uses embedded geometry. `kurbo` 0.13.1 converts the SVG paths to line strips for egui. Limit the input to reviewed local geometry. Exclude scripts, external references, network fetches and user-supplied SVG. Keep colour under the control of the theme.
- Use the 24-unit view box at 16, 20 and 24 logical px. The source stroke is two design units. Draw it at **1.5 logical px** for each size. Keep the mark centred. Retain the 24 × 24 minimum interactive target, a single focus stop, a visible label for each meaningful state and an accessible name for each action. Follow the [icon rules](../design-system/tokens.md#interface-icons).
- Use IBM Plex Sans for prose and JetBrains Mono NL for numeric roles. Retain the five separate text faces, sizes, line heights, comfortable default and compact option. The evaluated Noto faces do not enter the application. Keep the Line app icon, wordmarks and Fan Kit unit unchanged.
- The desktop ships without an icon font. The historical Material Symbols subset is confined to the [local comparison](../design-system/README.md#explore-locally). Keep its provenance and notices with the comparison resource. The main preview uses the same icons as the desktop.

## Consequences and verification

An outline can share the theme foreground and a consistent stroke across sizes. The renderer must preserve small dots, counters and gaps at fractional scales. A correct name alone cannot establish that the mark is readable.

Check that every assignment resolves, every symbol has an intended use, and each state group retains its distinctions. Preserve the three deliberately unmarked defaults. Compare the actual marks in both densities and all three themes, including selection, focus and disabled controls. Retain O-107’s magnified checks at 100, 125 and 150% and the wider [R-UI-17 display matrix](../design-system/tokens.md#rendered-checks). Verify the release package contains the Tabler licence and the five unmodified text faces, with no comparison font. Native and installed acceptance remain separate from source and preview checks.
