# ADR-0019 — Four display modes and Flieder UI

> **Doc type:** Decision record — Accepted. Last reviewed: 2026-12-28.

- **Decision.** On 28 December 2026 the owner approved four display modes, preserved product profiles and the requirement to implement and test UI changes in Flieder UI first, including changes with a single consumer. See [O-153](0000-open-points.md).
- **Scope.** This supersedes the three-mode limit in [ADR-0016](0016-language-and-accessibility.md) and the associated display matrix in [ADR-0017](0017-tabler-outline-icons.md). It extends the implementation choice in [ADR-0005 D6](0005-rust-and-egui.md). O-83, O-112 and O-151 continue to govern the Sky profile.
- **Requirements.** [R-UI-7, R-UI-17 and R-UI-17a](../plan/01-requirements.md). The language contract of R-L10N-1 and legal unit of R-UI-19 remain intact.

## Decision

Separate the colour profile from the mode. Provide Dark, Light, Dark high contrast and Light high contrast. Follow system resolves to a mode at startup and when preferences change. Preserve explicit choices. Interpret the saved `high_contrast` value as Dark high contrast. Preserve settings, pending edits, focus, reading order, shortcuts and selection across appearance changes.

Keep Tallyline Sky and its slate surfaces, IBM Plex Sans, JetBrains Mono NL, Tabler outlines and Line artwork. Make dark violet available as a shared profile. The shared type option uses Noto Sans Regular and SemiBold. Profile changes have no authority over the destination, confirmation policy, state dictionary or protected text.

Use [Flieder UI](https://github.com/greluc/flieder) for both theme resolution and Fluent. Obtain Sky and Violet profiles, colour roles and contrast checks from `flieder-design`. Use `flieder-egui` for styles and accessible controls. Use the independent `flieder-i18n` crate for the Fluent runtime and shared labels. The `fluent` feature also exposes it through `flieder_egui::i18n`.

## Flieder UI first

Inspect the existing Flieder UI APIs and tests before any UI work. Reuse an existing capability when it meets the need. Every new or changed component, custom widget, variant, interaction or user experience pattern and every theme, Fluent or accessibility helper must be implemented, tested and documented in Flieder UI before integration here. This applies even when Tallyline is the sole consumer. Extend a public API with typed inputs and events. Local copies, forks and styling or behaviour overrides that bypass the API are prohibited.

The Tallyline UI composes screens, binds domain data and actions, supplies product text and assets and connects system adapters. It retains numeric validation, command guards, state meanings and language preferences. The protected Fan Kit notices stay byte-identical in English in every language. Apply the [integration procedure](../design-system/shared-components.md#implementation-order) to changes to existing widgets as well as new work.

## Consequences

The UI adapter consumes compatible published Flieder UI crates under [S-1 to S-7](../plan/10-supply-chain-security.md) and [ADR-0015](0015-dependency-updates.md). Until a release qualifies, prepare the integration and its acceptance cases here and leave the feature unavailable. Keep a single egui version in the application. Review licences, fonts and the legal catalogue before distribution. This decision grants no publication rights, dependency exceptions or new platform permissions.

Exercise each profile and mode against the [rendered checks](../design-system/tokens.md#rendered-checks) and [accessibility protocol](../design-system/accessibility-report.md#acceptance-protocol). Include dark and light high-contrast variants in all checks that refer to high contrast. Record implementation progress and remaining native acceptance in the [roadmap](../plan/04-roadmap.md).
