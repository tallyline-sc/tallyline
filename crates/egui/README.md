<!-- SPDX-FileCopyrightText: 2026 Lucas Greuloch -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# `tallyline-egui`

Tallyline theme tokens and reusable widgets for egui 0.38.1.

Follow [Flieder UI first](../../docs/design-system/shared-components.md#implementation-order).
Implement and test all widget changes and variants in Flieder UI, including
those used only by Tallyline. Use this crate to connect product data and
assets to the admitted public API. Keep new features pending until the
library release qualifies.

The crate provides dark, light and high-contrast palettes, two densities, reduced motion,
20 named type styles and a shared [outline catalogue](src/symbols.rs). The widgets include
`IconButton`, `Chip`, `DeltaBadge`, `Field`, `Panel` and `Toast`.

```rust,ignore
use tallyline_egui::{apply_theme, Density, Motion, Theme};

apply_theme(ctx, Theme::Dark, Density::Comfortable, Motion::Full);
```

`design/tokens.json` is a snapshot of `ui/design-tokens/`. The workspace test
`tallyline_egui_tokens_match_the_design_system_sources` compares the snapshot
with those DTCG source files. `src/tokens.rs` contains the generated resolved
colour tables. The [four-mode design](../../docs/adr/0019-shared-egui.md)
includes `tokens::LIGHT_HIGH_CONTRAST` for the offline previews. The desktop
`Theme` selector still has three choices.

Corrected 2026-12-12. [ADR-0017](../../docs/adr/0017-tabler-outline-icons.md) selects the
197 [Tabler outlines](assets/tabler.svg) and [Tallyline gamepad](assets/gamepad-off.svg).
`kurbo` 0.13.1 supplies path geometry for egui. Use the shared [size and colour rules](../../docs/design-system/tokens.md#interface-icons).
The desktop uses no icon font. The [local comparison](../../docs/design-system/README.md#explore-locally)
alone uses the historical Material Symbols subset.

The desktop loader installs five separate IBM Plex Sans and JetBrains Mono NL text faces.
See [component adoption](../../docs/design-system/components.md) for the supplied archive
identities, the scope of current tests and the remaining native checks.
