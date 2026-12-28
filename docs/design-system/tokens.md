# Design tokens

> **Doc type:** Living spec — current. Last reviewed: 2026-12-28.

Corrected 2026-12-12. [ADR-0005](../adr/0005-rust-and-egui.md) and O-112 place native styling in [tallyline-egui](../../crates/egui/). The JavaFX mapping is historical. The source and resolved values are checked in Rust. O-73 fixes the minimum viewport. The hover mark and light minor outline meet the contrast floor against their actual backgrounds. The egui crate reconciles its committed snapshot against the DTCG sources. See [component adoption](components.md) and the [measurements](accessibility-report.md).

[`ui/design-tokens/`](../../ui/design-tokens/) holds the maintained sources. The original DTCG conversion used Claude Design system Tallyline version `1791542897-a5d3` (2026-10-09). The archive is a reference only and the converter was removed on 2026-10-12. [ADR-0004](../adr/0004-design-system.md) records the schema and [ADR-0017](../adr/0017-tabler-outline-icons.md) governs the current icon assignments.

## Four Sky modes

[ADR-0019](../adr/0019-shared-egui.md) separates profile, brightness and contrast. The [light high-contrast source](../../ui/design-tokens/theme-light-high-contrast.tokens.json) resolves to `LIGHT_HIGH_CONTRAST` in the Rust palette. The offline previews use it directly. Both high-contrast modes have opaque scrims and no shadows. Manual selection in the native application and new shared profiles remain open.

## Files

| File | Contents |
|---|---|
| `tokens.resolver.json` | The [DTCG Resolver Module 2025.10](https://www.designtokens.org/TR/2025.10/resolver/) document: one set `base` and one modifier `theme` with the contexts `dark` (default), `light`, `high-contrast` (dark) and `light-high-contrast` |
| `base.tokens.json` | Theme-independent tokens in the [DTCG Format Module 2025.10](https://www.designtokens.org/TR/2025.10/format/): `font-face`, `font-family`, `typography` (20 styles), `spacing` (10), `radius` (3), `width` (7), `size` (17, two of them deprecated), `motion` (2 durations, 1 easing) |
| `theme-<id>.tokens.json` | Per theme: `color` (99 tokens, [DTCG Color Module 2025.10](https://www.designtokens.org/TR/2025.10/color/), sRGB with `hex`) and `shadow` (3) |
| `pairings.json` | The declared foreground/ground pairs with their required ratio per theme (593 declarations, 794 evaluations because both high-contrast palettes share 201 pairs) and the co-occurrence list |
| `states.json` | The state ids with label, icon, tokens and accessible text (195 active, one retired). See [states.md](states.md). |
| `navigation.csv` | Icon choices by desktop and gallery action |
| `icon-mapping.csv` | Migration reference for the 156 former Material names |

The three DTCG modules are Final Community Group Reports of 28 October 2025 (checked on designtokens.org on 2026-10-09). Our own data sits under the `$extensions` key `tallyline` (the product name, O-8).

## Conversion rules

- **Colours:** every value is either an alias `{color.<name>}` or an sRGB object with `components` (0–1), `alpha` and the six-digit `hex`. Only `scrim` is translucent, and only in dark and light; high contrast has no translucent colour.
- **Shadows:** single layer, zero spread. A shadow that is `none` in a theme is kept as a fully transparent shadow marked `"none": true` in `$extensions`, so every theme defines every token.
- **Typography:** DTCG `typography` with `letterSpacing` 0 and a unitless `lineHeight` (line height ÷ font size); the line height in px is kept in `$extensions` as `lineHeightPx`. Weights are 400, 600 and 700; 600 uses a dedicated face.
- **Font families:** one family per style, without the fallback chain of the web previews (J4).
- **Lengths:** px at the 14 px base, as in the system.
- **Retired tokens:** a token whose usage in the system starts with "Retired YYYY-MM-DD" keeps its value and gets the DTCG `$deprecated` property (Format Module §5.2.4) with that date. No view and no generated sheet may use it; it stays only so that references do not break.
- **Motion:** the system's README defines 120 ms (hover, pressed), 160 ms (selection, panel open) and `ease-out`, but its `tokens.json` has no motion family; the converter adds them as `motion.duration-hover`, `motion.duration-select` and `motion.easing-standard` (`[0, 0, 0.58, 1]`).
- **Validation:** the 2026-10-09 Java conversion record is historical. Current tests check the source snapshot, native palettes, pairing floors, state references and minimum measurements. They do not certify every DTCG rule.

## JavaFX mapping

> Superseded 2026-10-12 by ADR-0005 D6 (the mapping to egui replaces it; kept as the record of the JavaFX handoff). The SP-n findings it cites are JavaFX spike results.

| Token | JavaFX 27 CSS |
|---|---|
| colour `<name>` | looked-up colour `-tl-<name>` on `.root`, written as `#rrggbb` or `rgba(r, g, b, a)`; never `-fx-`, never `hsl()` or a named colour (J2). The prefix is required: an unprefixed lookup such as `red` overrides the named colour (SP-3) |
| length `<n>px` | written as a **literal** `<n ÷ 14>em` into the generated sheets where the node's font is the root font; an `em` resolves against the font of the node that uses it (SP-1), so exceptions are listed per component in `components.md`. Size lookups fail for padding, insets, radii and border widths (SP-1), so lengths are never runtime lookups |
| `typography` | `-fx-font-family` with one family (a list is no fallback), a literal `-fx-font-size` in em (a lookup is a parse error, SP-1), `-fx-font-weight` 400 or 700 only; weight 600 is `-fx-font-family: "IBM Plex Sans SmBld"` at normal weight, because weights up to 600 render regular (SP-4). The family names are "IBM Plex Sans", "IBM Plex Sans SmBld" and "JetBrains Mono NL"; IBM Plex Sans lacks ● ▲ ▼ ⚠, which are drawn as icons |
| `lineHeight` | `-fx-line-spacing` = line height − the face's natural line height at that size; the natural line height is measured per face in SP-4, and `lineHeightPx − fontSize` is only an upper bound |
| `shadow` | `dropshadow(gaussian, <colour>, <radius>, 0, <x>, <y>)` with `radius = 1.5 × blur` (a CSS blur radius `b` is a Gaussian with σ = b ÷ 2; the JavaFX kernel radius is 3σ), capped at 127; `none` sets no effect; one effect per node (J13) |
| `motion` | `transition` with literal durations inside `@media not (prefers-reduced-motion)`; a duration lookup fails in transitions (SP-1) but works for tooltip delays |

Root font size = max(`Font.getDefault().getSize()`, 14 px) × the user's text-size factor (handoff §5).

## Values

**Type styles** (px at the 14 px base; family `sans` = IBM Plex Sans 3.006, `mono` = JetBrains Mono NL 2.304):

| Style | Family | Size / line height | Weight |
|---|---|---|---|
| `display-name` | sans | 40 / 44 | 700 |
| `heading-1` | sans | 22 / 28 | 700 |
| `heading-2` | sans | 18 / 24 | 600 |
| `heading-3` | sans | 15 / 20 | 600 |
| `label-caps` | sans | 12 / 16 | 600 |
| `body` | sans | 14 / 20 | 400 |
| `body-strong` | sans | 14 / 20 | 600 |
| `ui-small` | sans | 13 / 18 | 400 |
| `caption` | sans | 12 / 16 | 400 |
| `button` | sans | 14 / 20 | 600 |
| `chip` | sans | 13 / 18 | 600 |
| `table-header` | sans | 12 / 16 | 600 |
| `table-name` | sans | 14 / 20 | 600 |
| `table-text` | sans | 14 / 20 | 400 |
| `table-meta` | sans | 13 / 18 | 400 |
| `numerals` | mono | 14 / 20 | 400 |
| `numerals-strong` | mono | 14 / 20 | 700 |
| `numerals-large` | mono | 18 / 24 | 700 |
| `mono-log` | mono | 13 / 18 | 400 |
| `keycap` | mono | 12 / 16 | 400 |

**Spacing:** 2, 4, 6, 8, 12, 16, 24, 32 px; cell padding 8 px (compact) and 12 px (comfortable). **Radius:** 0, 2, 4 px. **Width:** hairline 1, state 2, focus ring 2, focus gap 1, frame accent 2, selection mark 4 px.

**Size.** Comfortable rows start at 36 px and compact rows at 28 px. Standard controls start at 32 px and small and in-cell controls at 24 px. Icons measure 16, 20 or 24 px within their targets. Keep the 48 px rail, 232 px sidebar, 40 px minimum top bar, 28 px minimum status bar and 96 px Fan Kit logo frame. The 1280 × 720 design reference is historical. The desktop minimum is 800 × 640 logical pixels before zoom. O-73 requires separate hit areas of at least 24 × 24 logical pixels after app scaling in both densities. At 80%, enlarge a compact control or its row to preserve that floor. The 20 and 28 px `size-crop-thumb-*` tokens are deprecated with CropThumbnail. No view shows a fixed-height crop column.

## Interface icons

Updated 2026-12-13. [ADR-0017](../adr/0017-tabler-outline-icons.md) and O-151 adopt [Tabler Icons 3.58.0](https://github.com/tabler/tabler-icons/tree/v3.58.0/icons/outline) and one Tallyline outline. The [sprite](../../crates/egui/assets/tabler.svg) contains 197 symbols. [Gamepad off](../../crates/egui/assets/gamepad-off.svg) represents a closed game. The text fonts, product artwork and Fan Kit unit are independent of this catalogue.

| Size token | At 100% | Typical placement |
|---|---|---|
| `size-icon-sm` | 16 logical px | Inline states, dense rows and small controls |
| `size-icon-md` | 20 logical px | Navigation, buttons and standard controls |
| `size-icon-lg` | 24 logical px | Large cues, empty states and gallery comparison |

Draw on a 24-unit grid in the current foreground colour. Keep `width-icon` at 1.5 logical px across all three sizes. Centre the mark in the target. At 100% even a 16 px mark needs a 24 × 24 px target if interactive. A visible label and its icon share one hit area and focus stop. In the narrow rail supply the name in the tooltip and accessible label. Keep state text visible. Never rely on colour or a shape alone.

Choose the symbol by context. [State IDs](../../ui/design-tokens/states.json) and [navigation actions](../../ui/design-tokens/navigation.csv) take precedence over the [156 legacy name mappings](../../ui/design-tokens/icon-mapping.csv). For example, use `eye-question` for a reading check and `help-circle` for Help. Keep label, state ID and accessible text stable when artwork changes.

## Rendered checks

[ADR-0016](../adr/0016-language-and-accessibility.md) sets the required behaviour. The desktop scales text and controls together at 80%, 100% (default), 125%, 150%, 175% and 200%. Check both bundled languages at every step. Independent platform text scaling and installed accessibility checks remain open. See the [evidence](accessibility-report.md).

- **Icons.** Compare all sizes across the four modes in the [offline specimen](README.md#explore-locally). Examine the native render separately at 80, 100, 125 and 150%, including small gaps and adjacent marks. Inspect the label, focus ring and clipping in both densities. Check a long sidebar label, narrow rail, ageing reference and selected row.
- **Readable crop (R-UI-3/11).** Measure the rendered body cap height and source digit cap height in consistent pixel units. Use the smallest positive integer magnification that makes digits at least twice the body cap height, with nearest-neighbour sampling. For example, at a 14 px base a cap height of 0.698 em gives about 9.8 px. Verify the actual height of the rendered face, including any pack font. With source digits of 7 px the factor is 3. No fixed 32–96 px crop height applies. Apply this in both the DetailStrip and the confirmation dialog. Grow the strip and provide keyboard scrolling for overflow. Missing measurements require explicit guidance and an inspectable crop. Test fractional display scaling, changing displays and a skewed source against known synthetic pixel boundaries.
- **Combined states.** Render dark and light at both contrast levels with the actual fonts, icons, alpha and backgrounds. Measure the final foreground and adjacent composites for text, focus, selection, confidence, deviation and borders in the gallery combinations. Require text contrast of at least 4.5:1 and non-text indicators of at least 3:1. Preserve the higher declared pairing targets, including 7:1 for high-contrast text. Test greyscale legibility, selection plus focus on a marked field and focus against the dialog scrim. Token comparisons alone leave rendered acceptance open.
- **Display matrix.** At the 800 × 640 logical minimum and larger windows, exercise keyboard-only flows at 100, 125, 150, 175, 200 and 250% display scale and move between displays of different scales. Test Windows and Linux X11 and native Wayland on AMD64 and repeat on planned ARM64 targets before claiming support.
- **Text and reflow.** Test both bundled languages, both densities and long regional translations. Exercise the six combined sizes from 80% to 200% independently of display scaling. Also test text alone through 200% and each app size with the reported system text scale through its maximum. Count each setting once. Record missing platform support. At 320 logical pixels wide, panels, lists, forms and dialogs must work with vertical scrolling alone. Preserve information, unit groups and all actions. Give inherently two-dimensional tables and images keyboard scrolling and a structured alternative. Expose any shortened name in full on focus and to assistive technology.
- **Focus.** Keep the 2 px inset ring and 1 px gap around the whole target distinct from selection and validation. Test the final adjacent colours on every edge, including tinted or overlapping states. Scroll the focused control and label clear of toolbars, notices, the status area and overlays. Verify the 24 × 24 px minimum hit area independently of the visible glyph.
- **System changes.** Under Follow OS, honour reported high contrast at startup and on change. Keep manual High contrast on Windows and Linux and preserve explicit theme choices. Verify reported text and motion settings both at startup and during use. Record unavailable signals per host. The current light and dark toolkit events leave automatic high contrast, full text sizing and mixed-display acceptance open.

## Motion and timing

Use the existing duration tokens only where a transition helps explain a change. Keep typing, keyboard focus, selection feedback and safety decisions immediate. No decorative animation or flashing. A transition must finish within 300 ms and leave the same information visible when still. Keep essential notices available until resolved or dismissed.

When the system or user asks for reduced motion, set transition durations to zero, including any transition already running. Replace a spinner with a steady symbol and localised progress text. Test reduced motion while the game runs, while the app is in the background and while a job changes state. Timing must never imply success, move focus or trigger a command.

The colour values per theme are in the theme files; their contrast results are in [accessibility-report.md](accessibility-report.md).

## Regenerating

The original Java conversion scripts were removed on 2026-10-12. Edit the source and [versioned snapshot](../../crates/egui/design/tokens.json) together. Update affected [native values](../../crates/egui/src/tokens.rs), pairings and state references in the same change. Run `cargo test --locked -p tallyline-egui -p tallyline-ui`, inspect the [local specimen](README.md#explore-locally) and run `cargo xtask check`. The preview renders the sources and does not update them.

## egui typography and alpha checkpoint (2026-11-03)

Corrected 2026-11-03: resolved Rust scrims preserve source alpha: dark 204, light 230 and high contrast 255 out of 255. The requested manual-value modal consumes this token. All 20 type styles register their exact face/size. Current reference-browser headings, review and confirmation headings, required-decision emphasis, action labels and existing widgets select semantic `TypeStyle::text` roles with explicit line heights. Current price/SCU labels use `numerals-strong`, reference/delta details use `numerals`, and confirmation values use `numerals-large`. Other standard egui labels retain natural line height. `FontFace` shares names with the separate-file loader. Action labels explicitly select the named button face, size and line height. The face versions and source licences for current builds are recorded in [NOTICE §2.12](../../NOTICE). See [component adoption](components.md).
