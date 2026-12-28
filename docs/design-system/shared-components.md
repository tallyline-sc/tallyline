# Flieder UI integration for Tallyline

> **Doc type:** Living plan — accepted target, partial implementation. Last reviewed: 2026-12-28.

[ADR-0019](../adr/0019-shared-egui.md) sets the target for Tallyline to use [Flieder UI](https://github.com/greluc/flieder) for themes, keyboard interaction and Fluent localisation. The [offline previews](README.md#browser-previews) and Rust colour tables implement four Sky modes. The desktop currently offers three. Flieder UI adoption, the violet profile and native Light high contrast remain open. See the [development checklist](../development.md) for workflow ownership.

## Profile and mode selection

Keep **Sky** as the Tallyline profile. Its dark variant pairs slate surfaces with `#7CC3EF`. Offer **Violet** as a first-class alternative with a dark violet accent. The optional `noto-sans` feature is the proposed source of Noto Sans Regular and SemiBold for shared profiles. Sky keeps its existing text faces. A team could supply a named profile with its own accent. Keep the saved personal choice ahead of the team default, followed by Sky. Test each profile in every mode. A failing combination should keep its last valid appearance and explain the failed check. A profile controls presentation only.

| Choice | Current behaviour | Target mapping |
|---|---|---|
| Follow system | The [resolver](../../crates/ui/src/theme.rs) receives light or dark and falls back to dark. | Resolve brightness and reported high contrast at startup and on change. Offer all manual choices when signals are missing. |
| Dark and Light | Explicit modes. | Preserve the saved choice independently of profile and system changes. |
| Dark high contrast | The existing High contrast palette uses dark surfaces. | Read the saved [`high_contrast` key](../../crates/workflows/src/api/model.rs) as dark high contrast. |
| Light high contrast | Available in both offline browser previews as `light-high-contrast`. | Expose the light ground, opaque layers and dark text in desktop settings. Check the actual focus, selection and field combinations as for dark high contrast. |

Follow system is a preference that resolves to one of four modes. Changing colour, language or size should leave the active field, raw decimal input, caret and selection intact. A focused price under review should still show its reading source, the signed change and the confirmation action. Keep the test mode label and symbol visible beside the destination. The existing `env-test-*` colours use violet, so an accent alone cannot identify a test. Keep LIVE as a channel and Test as a sending mode.

## Implementation order

The [Flieder UI first rule](../adr/0019-shared-egui.md#flieder-ui-first) applies to fixes, new features and variants, including bespoke widgets used on a single screen.

1. **Check the library.** Inspect the public APIs, examples, tests and available releases for the component or interaction. Reuse the supported configuration when it covers the requirement.
2. **Close gaps in Flieder UI.** Start with a failing public API test there. Implement the component, UX behaviour or theme, Fluent or accessibility helper behind a narrow, extensible API. Document its inputs, events and variants. Cover the affected modes, keyboard and pointer paths, focus, AccessKit semantics, long translations and scaling. Keep product data and services out of the library.
3. **Check eligibility.** Identify the tested revision and the published release needed by Tallyline. While it is unavailable or ineligible, prepare the product data, wording, integration plan and acceptance cases. Leave the feature pending. Never add a local widget, fork, override or substitute implementation to bridge the gap.
4. **Compose and verify.** Once admitted, bind the library API to the product workflow. Migrate the affected existing component and remove redundant rendering and interaction code. Check the real control in the gallery and the desktop flow. Record both sets of results and any outstanding native checks in the [review template](../../.github/PULL_REQUEST_TEMPLATE.md).

For example, a price editor's input behaviour, focus and accessible feedback belong in Flieder UI. Tallyline supplies the amount, unit, validation result and wording. It decides when a change invalidates approval or blocks submission.

## Who owns each behaviour

| Area | Shared target | Tallyline responsibility |
|---|---|---|
| Colour and sizing | `flieder-design` provides Sky and Violet, typed roles, contrast checks, accent selection and four resolved modes without an egui dependency. | Use the [Tallyline tokens](tokens.md) as the Sky reference and retain product roles. Keep IBM Plex Sans, JetBrains Mono NL, comfortable 36 px rows and compact 28 px rows. Enlarge rows when a target needs more room. |
| Controls | `flieder-egui` owns widget rendering, editing behaviour, badge variants, focus, activation and accessible notices. | [`tallyline-egui`](../../crates/egui/) connects controls to numeric rules, deviation thresholds, [Tabler assignments](../adr/0017-tabler-outline-icons.md), reading states and product artwork. |
| Language | `flieder-i18n` supplies Fluent formatting and typed common labels without depending on egui. The `fluent` feature of `flieder-egui` re-exports this crate as `flieder_egui::i18n`. | The [catalogue](../../crates/ui/src/catalogue.rs) retains typed product messages, language selection and fallback. Keep amounts, game language, UEX terms and protected English notices local. |
| Accessibility | Flieder UI owns keyboard and pointer behaviour, dialog focus, non-drag alternatives, reduced motion, static progress and accessibility semantics. A changed notice is announced once. | [Desktop views](components.md#component-contract) supply stable identities, F8 review order, product messages and platform preferences. Preserve masking, redaction and command guards. Test that background updates never take focus. |

The [state dictionary](states.md) remains authoritative for all 195 active Tallyline states. A shared warning can draw the outline and expose an explanation. Only Tallyline decides whether a particular reading or deviation blocks a report.

## Theme and Fluent integration

The [Flieder UI workspace](https://github.com/greluc/flieder) has the root directory `flieder/`. The paths below locate the source for review. Only eligible published crates may enter Tallyline's dependency graph under its [dependency policy](../plan/10-supply-chain-security.md).

| Cargo package | Source directory | Rust entry point |
|---|---|---|
| `flieder-design` | `flieder/crates/flieder-design/` | `flieder_design::Theme` |
| `flieder-i18n` | `flieder/crates/flieder-i18n/` | `flieder_i18n::Catalogue` |
| `flieder-egui` | `flieder/crates/flieder-egui/` | `flieder_egui::appearance::apply` |

After dependency approval, resolve `Theme::Sky` or `Theme::Violet` from the saved profile and call `theme.profile(density)` with the selected `Density`. Use `profile.palette(mode)` for the desktop shell, queue and previews. The shared Sky accent matches `#7CC3EF`. Preserve the slate surfaces, including Dark `surface-0` at `#12202D`, when mapping Tallyline roles. Compare Sky against the existing snapshots before retiring duplicate palette definitions.

Replace the [local Fluent bundle](../../crates/ui/src/catalogue/pack.rs) with the shared catalogue. Pass the reviewed [British English](../../crates/ui/languages/en-GB/) and [German](../../crates/ui/languages/de-DE/) FTL sources separately to `Catalogue::try_new_with_options(language_tag, sources, options)?`, once per language. Preserve the current formatting of embedded values with `Options { isolate: false, ..Options::default() }`. Use `catalogue.label(Message::Apply)` for a shared label and `catalogue.format(id, args)` for a whole product message. Derive `id` from the local message type and pass `Option<&FluentArgs>`. Handle the returned `Result<Cow<'_, str>, Error>` at the adapter boundary. Fall back per message to British English without displaying raw keys.

Check both packs for duplicate IDs, missing values, matching variables, plural forms and accessible wording. Keep the commented source export and language manifests with Tallyline. Always read the two Fan Kit notices from the protected English source and verify their exact bytes in both languages. Switching languages must preserve pending input, focus and recognition settings.

## Compatibility evidence

On 28 December 2026 a separate Windows test project compared the Fluent runtime in Flieder UI with Tallyline's Fluent settings. It loaded 22 British English and 22 German FTL files. The two packs had the same 1,215 message IDs. All 2,430 results matched with sample arguments. The checks also covered the 26 shared labels in each language, singular and plural hours, missing arguments, unknown IDs and the exact bytes of both English Fan Kit notices.

The same test project resolved Sky and Violet at both densities in all four modes. Main text and accent ink passed the mode's contrast threshold against the shared canvas, panel, control and selection surfaces. Action text passed against the accent fill. Tallyline's slate surfaces, native controls, rendering and assistive technology still need separate integration checks. The application dependency graph is unchanged.

## Adoption and verification

1. **Preserve preferences.** Follow [R-UI-7, R-UI-17, R-UI-17a and R-L10N-1](../plan/01-requirements.md), O-73, O-83, O-112 and [ADR-0016](../adr/0016-language-and-accessibility.md). Define the new preference, migration and restart tests before changing stored settings. Preserve the Fan Kit unit and its byte-exact tests.
2. **Admit the dependency.** [Supply-chain rules S-1 to S-7](../plan/10-supply-chain-security.md) require eligible crates.io releases. Check provenance, licensing, native scope, Rust compatibility and a single egui version. Exclude Git dependencies, external paths, patches and copied library sources. Follow the [update policy](../adr/0015-dependency-updates.md) for the lockfile, separate vendor hashes, notices and inventories.
3. **Move one control first.** Compare a labelled button and a persistent notice with the existing [native gallery](README.md#native-widgets) using synthetic observations. Check cancellation, visible focus, language switching and the AccessKit tree. Remove each duplicate implementation when its replacement passes. Resolve the [shell](../../crates/ui/src/desktop.rs) and [queue](../../crates/ui/src/submission_queue.rs) from one palette. Select the existing Fan Kit variant by surface brightness.
4. **Verify the full matrix.** Four modes × two profiles × two densities × two languages × six sizes give 192 combinations before operating-system scaling. Add each team profile separately. Both high-contrast modes use the same 201 [declared pairings](../../ui/design-tokens/pairings.json). Verify the resolved snapshot and [rendered checks](tokens.md#rendered-checks) together. Require 4.5:1 for text, 7:1 for high-contrast text and 3:1 for focus and other indicators. Check the 2 px ring and 1 px gap on every adjacent colour. At 80% a 30 px target before zoom preserves the 24 px minimum.
5. **Record native results separately.** Exercise 800 × 640 before zoom, 320 px reflow, independent text scaling to 200% and mixed displays up to 250%. Run the [acceptance protocol](accessibility-report.md#acceptance-protocol) with Narrator, NVDA and Orca. Publish gaps alongside results. Gallery and tree checks alone leave native acceptance open.
