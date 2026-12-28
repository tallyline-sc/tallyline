# Tallyline

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="branding/tallyline-wordmark-dark.svg">
    <img alt="Tallyline Line mark and wordmark" src="branding/tallyline-wordmark-light.svg" width="480">
  </picture>
</p>

<p align="center">Capture · Review · Report</p>

<p align="center">
  <a href="docs/user/desktop.md">Desktop guide</a> ·
  <a href="docs/plan/04-roadmap.md">Roadmap</a> ·
  <a href="docs/design-system/README.md">Design system</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

Tallyline is a Windows and Linux desktop client for reviewing Star Citizen commodity terminal data and reporting it to [UEX Corp](https://uexcorp.space). It combines manual entry with a local screenshot-recognition pipeline. UEX reference data supplies default values and plausibility bounds; explicit review decisions preserve the user's values.

> **Development status:** the M1 desktop foundation and manual reporting are being implemented. Reviewed manual Reports use a durable serial submission queue. Desktop capture/OCR integration, local AI selection and supported-system acceptance remain in progress. This repository does not yet provide a finished release.

Choose **Follow system**, **English (UK)** or **Deutsch** in **Settings → Language**. Both bundled languages work offline, independently of the game language. If saving fails, the previous language stays active and you can retry the focused choice with Space. [Languages and accessibility](docs/user/languages-and-accessibility.md) explains number entry, display settings and current limits. The [accessibility report](docs/design-system/accessibility-report.md) distinguishes verified results from open checks.

## Capture, review and report

| Step | What Tallyline provides |
|---|---|
| Capture | Manual commodity Drafts with optional user-entered faction affinity, resumable after restart; bounded image decoding and private screenshot-region foundations. Use the [corner inspector](docs/user/desktop.md#inspect-terminal-corners) for separate, masked views of the shop and location. For [ready queue images](docs/user/desktop.md#check-a-queued-image), [check uncertain file times](docs/user/desktop.md#check-an-uncertain-file-time) and adjust the proposed corners. Images older than 24 hours need a separate decision and remain for local review only. On Windows AMD64, request a local terminal match or a preview of commodities, prices, quantities and cargo sizes. After both checks, review the cached assortment and choose the terminal by name and UEX ID, even for one suggestion. For [two compatible screenshots](docs/user/desktop.md#compare-two-shop-images), distinguish matching names by UEX ID and compare both readings. Check the numbered images for gaps, repeated cards and goods seen only in part. Confirm numbered goods such as Ship Ammunition by UEX ID on each card or exclude them. [Preview both readings together](docs/user/desktop.md#compare-two-shop-images) to check catalogue hints, choose a price and stock from different cards or type corrections. Check the source and difference beside each working value. Use F8 or Shift+F8 to move between differences. [Add the reviewed images to a matching draft](docs/user/desktop.md#add-queued-images-to-a-saved-ocr-draft) or save them separately. Reopen a local OCR draft to review the original cards, choose another source or correct a price or stock value. [Split a saved draft](docs/user/desktop.md#split-a-saved-ocr-draft) by capture time or [merge two drafts](docs/user/desktop.md#merge-two-saved-ocr-drafts) after checking their combined page order and choosing each differing value. Compare possible readings and see recognition warnings separately from price and stock differences. The [workspace](docs/user/desktop.md#check-a-queued-image) also takes you to imported images after a restart. Automatic capture and full report recognition remain in progress. |
| Review | Exact decimal prices and SCU quantities, reference comparisons, price/stock/status counters, keyboard navigation and value-bound confirmation. Changing the game channel selects its mapped UEX version. A missing version blocks release. Passive refreshes preserve user input. Manual field commits and explicit actions save together; refused requests keep unfinished text. |
| Report | Explicit test mode, reviewed release into a durable serial queue, remembered account/mode and cancellation before sending. Uncertain sends never replay automatically; explicit row resolution and selective new-Draft copying retain the original attempt. Token-scoped quota reset and recovery are implemented; known unsaved quota answers keep applicable authenticated reads held. The queue supports cooldown partitioning and verified lifecycle reads. You can [withdraw an editable production row](docs/user/desktop.md#withdraw-a-row-at-uex) and follow its status in the queue. General copying from Submitted Reports and native acceptance remain open. |

Offline reference browsing and manual Drafts work without credentials. Onboarding and **Settings → UEX account** validate a masked key before saving it; session-only credentials are also supported. Actual OS-provider, real-service and native visual acceptance remain separate gates.

Settings presents existing theme, SCU tolerance, submission/age, updates, environment mapping and Game log preferences in one column of topic panels. Validation stays with its controls; SCU tolerance still requires an explicit valid save.

## Local recognition and privacy

Recognition is designed to run locally and without per-use inference charges. While the game runs, lightweight OCR is intended to handle extraction; optional local AI can cross-check results when resources are available. Model and engine combinations are still being evaluated.

- Images are never sent to cloud or LAN inference services.
- Small checks [the printed currency sign and the first digit](docs/panel-preparation.md#numeric-field-assignment) together. Review uncertain prices against the image. The [local VL-1.8 comparison](docs/research/paddleocr-vl18-corpus.md) runs separately from the desktop app. For a split [shop heading](docs/panel-preparation.md#shop-side-and-sections), keep both words and the toggle visible in the same capture.
- Planned recognition prefers a supplied runtime and models. If custom integration becomes excessive, local Ollama and requested model downloads are permitted; user installation is a last resort if bundled delivery cannot be implemented acceptably. AI remains optional, local and free of per-use inference fees; no engine or setup route is selected yet ([delivery policy](docs/adr/0013-conditional-ollama-delivery.md)).
- Confirmed screenshot regions stay in private application storage with integrity checks; original frames are not persisted.
- The local processed-file register keeps the original absolute path for each SHA-256 digest. Copies with identical content add no further paths. Keep the database and its backups private because paths can include your username.
- For each imported digest, the local capture queue records the capture time, its source and uncertainty, and the game channel with its UEX environment. If selection is pending, it records why and retains both channels when the folder and observed channels conflict. Local backups include these records. The register and queue store no image data. Import notifications identify an image only by its digest.
- In **Queue and history**, jump directly to the [next image awaiting a channel](docs/user/desktop.md#check-pending-game-channels). The queue explains how each confirmed channel was selected.
- The [desktop folder preview](docs/user/desktop.md#preview-a-screenshot-folder) estimates counts and lets you check access, edit file types, subfolders and UTC cutoffs, and change the game channel for each folder in this session. You can review its proposed UEX destination. On Windows, start a separate import for one folder or all active folders. The queue shows previously failed imports by reason at startup. On Windows, [review and retry a file set aside](docs/user/desktop.md#retry-a-file-set-aside-on-windows) before capture creation.
- The optional Game log witness is off by default and never fills Report prices, quantities or statuses.

The current Windows OCR runtime requires the separately installed [Visual C++ Redistributable for x64, version 14.44 or later](docs/adr/0009-visual-cpp-runtime-as-prerequisite.md). A complete initial installation profile and physical weak-PC acceptance remain unresolved. See [strictly local recognition delivery](docs/adr/0012-strictly-local-recognition-delivery.md), the [OCR concept](docs/plan/07-ocr-concept.md) and the [image and attachment guide](docs/user/desktop.md).

If the local database comes from a newer build or contains a backup marker, Tallyline stops before import and submission. The [startup notice](docs/user/desktop.md#when-the-database-cannot-open) explains what to check. A backup preview leaves the files in place.

## Windows installer and ZIP

The [Windows MSI](docs/user/desktop.md#windows-installer-and-zip) is in development. It installs Tallyline for the current user in `%LOCALAPPDATA%\Programs\Tallyline`, creates a Start menu shortcut and adds the folder to the user `PATH` if the exact entry is missing. The system `PATH` stays unchanged. A local rollback journal may retain the user `PATH` after uninstall. The plain ZIP creates no shortcut and changes no `PATH` entries.

## Run from source

Tallyline uses the pinned Rust toolchain in [rust-toolchain.toml](rust-toolchain.toml) and egui/eframe 0.38.1. Native code is limited to the registered exceptions in [ADR-0005](docs/adr/0005-rust-and-egui.md).

```powershell
cargo run --locked -p tallyline-app -- --assets crates/ui/assets
```

The assets argument selects the separately shipped fonts and app icon. Portable and installed images keep their approved resources beside the executable. A second launch activates the existing instance and does not start another writer.

Local builds identify themselves as **Development 0.0.0**. `target/debug/tallyline --build-info` (Windows: `tallyline.exe`) prints public compiled metadata including the Rust compiler version and exits before desktop startup. Release versions come from compile-time tag metadata.

To [start a translation offline](docs/user/languages-and-accessibility.md#adding-a-language), run `tallyline --export-language-template <absolute-directory>`. The destination must exist. Tallyline creates a new `en-GB` folder with the commented Fluent sources, manifest and licence. To check the edited messages without installing a pack, run `tallyline --check-language-template <absolute-template-directory>` on the copy containing the `.ftl` files.

Builds can keep generated outputs outside the checkout using `CARGO_TARGET_DIR`; also set external `TEMP` and `TMP` for test scratch directories. See [external workspace output commands](xtask/README.md#external-workspace-outputs).

The [desktop guide](docs/user/desktop.md) covers settings, storage, portable mode, reference environments, credentials, private attachments and release notices. The [queue record](docs/submission-queue.md) describes release, dispatch and recovery boundaries.

## Design and branding

[Explore the design system](docs/design-system/README.md) with the offline preview. Run `cargo run --locked -p tallyline-ui --example design_system` from the workspace and open `design-previews/index.html`. The example uses the desktop palette, type styles and local fonts. Try Dark, Light, Dark high contrast and Light high contrast. Light high contrast is available in the offline previews. The desktop still offers three modes. See the [Flieder UI integration plan](docs/design-system/shared-components.md) and [development checklist](docs/development.md). To compare the adopted outlines with the earlier Material Symbols, open `design-previews/tabler/index.html` after the same command. No server or UEX account is needed.

Choose **Continue** to work locally or expand account setup or test submission on the welcome screen. **Home** suggests a next step. **Settings → Text and controls** remembers one of six sizes from 80% to 200% (default 100%). Manual entry keeps environment, side and terminal visible before release. **Queue and history** distinguishes actions from automatic waits. See the [desktop guide](docs/user/desktop.md).

The **Line** mark, slate-blue surfaces, sky accent, IBM Plex Sans and JetBrains Mono NL follow the owner-selected Tallyline design system. Dark, light and high-contrast themes share the same state language.

Navigation and state indicators use [Tabler outline icons](docs/design-system/tokens.md#interface-icons) with a Tallyline symbol for a closed game. Text and numeric values stay in IBM Plex Sans and JetBrains Mono NL. The offline preview shares the icon set with the desktop.

The [branding folder](branding/README.md) contains ready-to-use GitHub avatars, social previews, outlined SVG wordmarks and app icons. Use the avatar for the organisation and the 1280 × 640 social preview for repository sharing. Logo colours are fixed within each exported variant.

Reference-browser headings, manual review/confirmation, action labels and existing widgets use semantic typography with explicit line heights; exact review values use Mono. Manual price/SCU and stock-tolerance inputs use right-aligned exact-string Mono numerals, muted aUEC/SCU, SCU and % unit suffixes and accessible names including their units. The [design adoption reference](docs/design-system/components.md) tracks the supplied archives, accepted decisions and implementation coverage. The desktop shell provides a persistent top bar, responsive navigation, scrollable pages and bottom status while retaining setup, account and update actions. Review-table composition and rendered native acceptance remain in progress.

<details>
<summary>Implementation details and acceptance boundaries</summary>

Build with `cargo build --locked -p tallyline-app`, then run `target/debug/tallyline --assets crates/ui/assets` (on Windows, `target/debug/tallyline.exe`). The explicit assets argument selects the separately shipped font files; an installed or portable image instead keeps `assets/fonts/` next to the executable. See the [desktop guide](docs/user/desktop.md) for the storage paths, portable marker and settings errors. An explicit second launch restores the existing window even when it is minimised. Reference browsing loads SQLite before refreshing public UEX endpoints in the background. Reference-data adapters use exact decimal values and environment/static Windows proxy support; PAC and per-protocol Windows proxy lists remain unsupported by the current upstream path.

Mutation scores also require retained cause logs; unrelated infrastructure failures invalidate the measurement. See [the evidence boundary and corrected historical results](docs/mutation-evidence.md).

Source builds can keep their build products and automatic xtask work outside the checkout through `CARGO_TARGET_DIR`; executable paths shown under `target/` use the default location. Set external `TEMP`/`TMP` as well for test and mutation scratch directories. See [external workspace output commands](xtask/README.md#external-workspace-outputs).

The optional **Game log witness** in Settings reads only version-validated local facts after explicit opt-in. It requires regular files for both the manifest and the log. Choose a channel, enable the witness and refresh to inspect sanitised buy-side observations; `cargo run -p ocr-eval --locked -- witness --channel <directory>` offers the same bounded read-only inspection. The finite allowlist now includes MIC-L2 Long Forest Station and Orbituary, with seven additional literal commodity names; [the validation record](docs/game-log-validation.md) lists the exact pairs and supported build. Prices, quantities and status values are never filled from the log (R-OCR-20).

The **Reference data** page lets you choose LIVE, HOTFIX, PTU, EPTU or TECH-PREVIEW and search terminal names, locations, commodity names and codes. It retains your selection and search during passive refreshes and displays the supplied cache state and endpoint ages. **Settings → UEX environment mapping** changes each channel independently of the optional Game.log witness. The status bar shows a one-line UEX staff notice. Manual entry and the Draft editor also show guidance for the report’s mapped environment. Both display at most 280 characters as plain text. Corrected 2026-11-02: an app-owned native worker publishes SQLite snapshots before refreshing from UEX.

Onboarding and **Settings → UEX account** accept a masked secret key, use the packaged app token when available and offer an expert own-token override. Read-only validation precedes durable saving; an explicit session-only choice keeps credentials in memory. Linux offers an owner-only plaintext fallback only after Secret Service is unavailable and its warning is confirmed; unsupported filesystems retain the session-only option. Offline browsing and Drafts remain usable. Real OS-provider and native visual acceptance are still pending (R-API-4, R-API-7, R-NF-4).

The manual editor names the commodity on each button that copies UEX values. Choose **Release Report in shown mode** or **Send test through queue**. Test always uses dry-run mode. If release is blocked, the editor identifies missing values and outstanding confirmations by field and row.

Queue history preserves the account and mode used for release. You can cancel before sending starts. Tallyline keeps the results of repeated account checks across restarts and never replays an uncertain send automatically. A new rejection notice gives the submission number and the next step. If UEX permanently rejects the game version, make a new capture with a supported version. See [the queue implementation and acceptance boundaries](docs/submission-queue.md).

Settings also offers optional **daily release updates**, off by default. A newer standard GitHub release appears as a passive notice with release notes; offline checks never interrupt work or take focus, and failed settings validation preserves saved preferences. Settings backup retention also survives clock changes. Downloads and installation remain your choice (R-NF-7, R-UI-16).

Starting Tallyline again activates the existing installed or portable instance. If activation fails, an already-running notice appears and no second writer starts (R-NF-10).

The offline licence browser has a bounded component list with keyboard selection, documented licence choices, upstream SPDX declarations and every bundled licence/notice file. Its wrapped, read-only document supports keyboard scrolling, selection and copying; the full GPL uses the same viewer. The current source graph uses egui/eframe 0.38.1. The [November adoption record](supply-chain/latest-stable-adoption.json) lists the versions, upstream constraints and native limits at that point. The [image intake record](supply-chain/image-intake-adoption.json) records decoder selection and the test-only encoder scope.

The shared image intake decodes SDR PNG (including full-precision 16-bit samples), JPEG and BMP into sRGB. It identifies HDR containers and unsupported colour encodings by content, gives SDR-copy advice and bounds file, header, pixel, profile and codec memory before decoding. Large supported inputs receive integer box reduction with their original dimensions recorded (R-CAP-8, R-OCR-17). Capture import controls and the recognition pipeline remain in progress. The headless OCR diagnostic now starts through an app-owned worker that verifies below-normal OS priority before running; production OCR scheduling remains open (R-NF-3).

Maintainers can check public UEX field/type/code changes without credentials through the existing API-spike CLI. The [contract drift guide](docs/public-api-contract-drift.md) explains the metadata-only baseline and the default-off, main-only weekly workflow; hosted activation remains pending.

Use **Help → Diagnostics → Preview local diagnostics** to inspect the masked build and display settings without sending or saving anything. The separate **Test UEX connection** button makes one public request without credentials. The [diagnostics reference](docs/diagnostics-export.md) describes the masked result, the two local sections and the file writer.

Use the offline [corpus capture and annotation guide](docs/user/corpus-capture.md) and `cargo run -p ocr-eval --locked -- inspect` to inspect conditions, expected values and sample readiness. Recognition metrics are not implemented yet.

The model-free [supplied panel tool](docs/panel-preparation.md) prepares upright safe shop/location crops with source transforms from independently supplied geometry. `ocr-eval prepare-panels` masks source-cell contact with the full-width upward half-plane of the supplied header supporting bottom edge before filtering and writes an exclusive bounded dump; automatic locate, text/tone measurements, corpus-wide crop review and recognition remain open.

Corrected 2026-11-03: game preferences persist independent channel-to-UEX mappings in settings schema 6, preserving witness and release-check choices across migration; the browsing controls save these mappings before applying them.

Startup config migration coordinates existing SQLite and exact settings bytes in one verified backup set, and refuses processing if the backup fails.

Corrected 2026-11-03: the schema-nine application database stores manual Drafts, price/stock/status review decisions and attachment metadata while preserving exact buy/sell averages and known terminal container limits; PTU snapshots contain no LIVE averages. Existing databases require a coordinated backup before migration. Manual Report now shows exact price/SCU/reference differences and price/stock/status counters, F8/Shift+F8 navigation and explicit value-bound confirmation dialogs. Passive reassessment preserves USER values and revokes approvals only under the documented worsening rule. Broader SCU empirical validation, native/provider and approved real-service acceptance remain open; manual release/submission uses the durable queue.

Reference snapshots now retain UEX acceptance switches, commodity tolerances and capped literal staff information independently of browsing availability.

Terminal priors now cache exact price/stock values and source provenance independently for 30 minutes; the typed reader accepts at most ten distinct terminal IDs and PTU snapshots omit LIVE priors.

The native reference browser now receives SQLite snapshots before its first network response and refreshes through the primary UEX host on an app-owned worker. Closing cancels pending GETs and joins the cache owner before releasing writer locks.

Reference status retains bounded Cloudflare Ray metadata and the injected UTC observation time for the last non-JSON response. The primary app uses the fixed `.uk` origin; the technical CLI requires explicit expert-host disclosure before sending credentials to an alternative host. Cached browsing remains usable after a transport failure.

Tallyline prepares local OCR telemetry mitigation before startup work. If required, it relaunches its own executable once with a private child environment; no separate launcher is needed. Windows keeps a waiting bootstrap parent without opening a helper console. The native OCR and packaged network verification remain in progress (R-NF-12).

Recognition integration now includes fixed Small model/dictionary/native data, verified private loading and an explicit headless Windows tensor diagnostic. Synthetic model outputs match the fixed dictionary classes. A developer-only portable raw-image/textline reader adds DB boxes, original-raster crops and lazy reusable sessions with explicit inactivity cleanup; desktop capture/recognition, Linux and complete installation-profile acceptance remain in progress (R-OCR-1, R-SEC-7).

The [public OCR corpus](corpus/README.md#entries) has 207 captures. Seven owner-verified sets cover 174 captures. The 33 Levski captures from patch 5.0.0 are available for smoke tests pending human review.

Developer-only typed Tiny/Small/Medium OCR research pairs now retain exact model/dictionary identities and private raw experiment receipts. They reuse the existing verified native runtime; production model selection, hardware evidence and complete delivery remain open (R-OCR-1, R-SEC-7; ADR-0012).

Corrected 2026-11-03: confirmed manual screenshot regions now persist at source scale in the private application data directory and remain viewable and encodable after the original is deleted or the process restarts. Missing or changed working copies block attachment use. SQLite schema 9 migrates after a coordinated backup and stores crop integrity plus account-specific screenshot requirement dates; an explicit clear action permits trying without an image. A headless-tested attachment editor component supports explicit local selection/cropping, full-size privacy review, time decisions and actionable blocks. The controls are composed into Manual Report using the current accepted account, including offline reference state. Manual release/submission uses the durable queue; native/provider and approved real-service acceptance remain in progress.

Prebuilt distribution helpers verify version/MSI limits, approved tools and sealed payload/legal/source inputs before fixture insertion. Rebuilt Development MSI/ZIP/deb/tar.gz packages have independent source, payload, legal and metadata inspections; see [their exact signed-source tuples](docs/prebuilt-package-verification.md) and [remaining packaging gates](docs/packaging-spike.md). Portable shared-library data keeps non-executable permissions when archives are written on Windows. Windows OS isolation, authenticated release and clean-OS/native acceptance remain open. Windows OCR retains the separately installed Visual C++ Redistributable prerequisite of ADR-0009; these checks do not establish a no-extra-prerequisite installation.


Prebuilt preparation now seals the existing app, approved native/model/font resources, complete legal material and exact packaging tools before token insertion. The retained seal detects changed bytes, unlisted files or a different helper; physical notice text must match the legal catalogue. The original IBM font licence encoding is restored to its selected upstream hash. Protected installer/source-duty acceptance remains in progress; see the packaging record.

Packaging verification now pins each target’s exact legal catalogue to reviewed source inputs. Secret-free source evidence also rejects a source archive that differs from its unpacked tree. Complete native source scopes and protected installer assembly remain in progress; see [the packaging record](docs/packaging-spike.md).

Manual Report now includes [guarded SCU review](docs/scu-review.md), with provisional 20 % / 16 SCU bands, independent tighten-only Settings, durable exact-value approvals, counters and F8/Shift+F8 navigation. The [policy evidence](docs/scu-policy-calibration.md) records the empirical limits. Corrected 2026-11-03: database schema 9 and settings schema 6 migrate after coordinated backups; manual release/submission uses the durable queue, while native visual acceptance remains in progress (R-VAL-2, R-VAL-7, R-UI-10..12).

Source preparation now verifies actual archived component bytes and seals a source reference before harmless fixture insertion. The normal check rejects stale legal source bindings. Protected installer and installed-system acceptance remain pending; see [the packaging record](docs/packaging-spike.md).

Distribution source checks also bind every workspace manifest, so feature-only changes invalidate stale legal source bindings even when Cargo.lock stays unchanged.

The packaging helper now includes fixed native backend adapters and independently inspected Debian archive/CRT prerequisite contracts. Actual final protected distributions and clean-OS/native acceptance remain pending; the Windows Visual C++ runtime prerequisite remains unchanged.

The shared onboarding/Settings UEX form includes always-visible key guidance, explicit **Show key / Hide key** and **Show token / Hide token** controls for user-entered values, and typed account feedback with distinct icons and theme tones. Values start masked; validation, replacement and clearing reset visibility. Token, connection and secure-store errors keep their own actionable wording. Keyboard focus reveals clipped credential controls at the minimum surface and double zoom; native accessibility/scale acceptance remains pending.

Corrected 2026-11-03: remembered validated accounts can release reviewed Reports to the durable queue offline; dispatch waits for successful validation in the current session. Replacement credentials close both release and sending until validated (R-API-7, R-SUB-2). Native/provider and approved real-service acceptance remain open.

The source foundation also contains a versioned local-VLM transcription parser and bounded answer retry contract. It does not select or run an inference engine or change the desktop recognition flow (R-VLM-5, R-VLM-10).

Corrected 2026-11-03: [manual submission recovery](docs/submission-queue.md) adds bounded retries only for proven unprocessed requests, persistent account and API-change pauses, explicit Retry now and actionable returned/rejected outcomes. A production refusal that still needs its receipt safety check remains held across restart and performs only read-only checks. Database schema 10 supersedes schema 9 after the coordinated database/settings backup; settings remain schema 6. Partial-row resolution, daily-quota reset scheduling, native acceptance and an approved real-service dry run remain separate gates (R-SUB-2, R-SUB-6, R-SUB-9, R-SUB-11).

A duplicate can wait for automatic retry only when the first row is known to have failed before storage and no earlier same-key send is unresolved. Otherwise inspect the [original submission and row evidence](docs/user/desktop.md#resolve-a-partially-accepted-submission). Cancellation, return to Draft and the attempt limit stop the retry timer.

The queue checks account refusals independently of the receipt quota. If a submission loses its reply, the queue shows the uncertain result after restart. Marking it received or not received records a local decision. Only a separate action creates a new Draft for review (R-SUB-4, R-SUB-9, R-SUB-11).

</details>

## Documentation

| Area | Start here |
|---|---|
| Product scope and delivery | [Requirements](docs/plan/01-requirements.md) · [Roadmap](docs/plan/04-roadmap.md) |
| Architecture and domain | [Architecture](docs/plan/02-architecture.md) · [DDD and TDD](docs/plan/11-ddd-and-tdd.md) |
| Design | [Design system](docs/design-system/README.md) · [Tokens](docs/design-system/tokens.md) · [Branding](branding/README.md) |
| Recognition and test data | [OCR concept](docs/plan/07-ocr-concept.md) · [Corpus capture guide](docs/user/corpus-capture.md) · [Next local-reader evaluation (provisional)](docs/local-reader-evaluation-next.md) · [Verified-reference reader reassessment (development)](docs/local-reader-verified-reassessment.md) |
| Build and release | [Release process](docs/release-process.md) · [Packaging gates](docs/packaging-spike.md) · [Dependency pins](docs/dependency-pins.md) |
| Verification | [Mutation evidence, 32-partition capacity candidate and withdrawn historical scores](docs/mutation-evidence.md) · [Public API drift](docs/public-api-contract-drift.md) · [Diagnostics export](docs/diagnostics-export.md) |
| Decisions and remaining checks | [ADRs and open points](docs/adr/0000-open-points.md) |

<details>
<summary>Complete engineering plan</summary>

| Document | Contents |
|---|---|
| [01 – Requirements](docs/plan/01-requirements.md) | Functional and non-functional requirements, assumptions |
| [02 – Architecture](docs/plan/02-architecture.md) | Crates, data flow, domain model, platform integration, data-flow inventory |
| [03 – Language decision (ADR-0001)](docs/plan/03-language-decision.md) | Java vs. Rust, evaluation; superseded by ADR-0005 (kept as the record of the evaluation) |
| [04 – Roadmap](docs/plan/04-roadmap.md) | Milestones M0–M5 with acceptance criteria, requirement coverage, risks |
| [05 – SC-Datarunner-UEX bug analysis](docs/plan/05-datarunner-bug-analysis.md) | Known bugs of the predecessor and our fixes |
| [06 – UEX API](docs/plan/06-uex-api.md) | Endpoints, payload, open verification points |
| [07 – OCR concept](docs/plan/07-ocr-concept.md) | Pipeline, screenshot observations, lessons from basetool-sc-extractor |
| [08 – Review](docs/plan/08-review.md) | Plan review: corrected errors, closed gaps, open points |
| [09 – Engineering principles](docs/plan/09-engineering-principles.md) | Modularisation, clean code, tests, definition of done, the native-code exception register – with enforcement |
| [10 – Supply-chain security](docs/plan/10-supply-chain-security.md) | Threat model, securing dependencies, build, CI and releases, licence gates |
| [11 – DDD and TDD](docs/plan/11-ddd-and-tdd.md) | Ubiquitous language, bounded contexts, aggregates and invariants; test-driven approach |
| [Release process](docs/release-process.md) | Versioning, release checklist, licence compliance, upgrade/downgrade, patch-day and API-change procedures |
| [ADR-0002 – Modules by bounded context](docs/adr/0002-modules-by-bounded-context.md) | Why the core is cut by bounded context and adapters by technology (in Rust: Cargo workspace crates) |
| [ADR-0005 – Rust and egui](docs/adr/0005-rust-and-egui.md) | Implementation in Rust with egui; native code only by registered exception (`ort`, bundled SQLite, the TLS provider); supply chain, licence allowlist and packaging for Rust |
| [ADR-0003 – Licence and contributions](docs/adr/0003-licence-and-contributions.md) | GPL-3.0-or-later, DCO and CLA, the Star Citizen Fan Kit unit, notice and source duties, licence gate |
| [ADR-0010 – Release token delivery](docs/adr/0010-release-token-delivery.md) | Separate protected packaging jobs and replacement-token releases |
| [Open points](docs/adr/0000-open-points.md) | The single register of open owner decisions and open verifications |
| [Dependency pins](docs/dependency-pins.md) | Tags of SHA-pinned GitHub Actions; versions and checksums of CI tools |
| [Design-system brief](docs/prompts/design-system.md) | Staged brief for Claude Design: an original design system and a screens canvas, at genre level close to the current Star Citizen website and forum, with the Fan Kit unit and the About dialog; with its [stage messages](docs/prompts/design-system-kickoff.md), the [owner checklist](docs/prompts/design-system-owner-checklist.md) and the [JavaFX handoff](docs/prompts/design-system-javafx-handoff.md) for Claude Code (historical since ADR-0005; the egui rendition replaces it, O-112) |

</details>

## Contributing and security

Plan reviews, redacted corpus captures and code contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md), the [Contributor Licence Agreement](CLA.md) and the [Code of Conduct](CODE_OF_CONDUCT.md). Commits carry a DCO sign-off from `git commit -s` and a Conventional Commits message; pull requests retain the individual commits.

Every contributor signs the CLA once; the [signature roster](docs/cla-signatures.md) records it. Pull requests are merged without squashing.

Report vulnerabilities privately using the process in [.github/SECURITY.md](.github/SECURITY.md).

## Licence and project status

Tallyline is free software under **GPL-3.0-or-later**, without warranty; see [LICENSE](LICENSE). The licence covers project code and documentation. Screenshots and Fan Kit artwork retain their own licences, and the Code of Conduct uses CC-BY-SA-4.0. [REUSE.toml](REUSE.toml), [LICENSES/](LICENSES/) and [NOTICE](NOTICE) record those boundaries. Every release ships the required legal texts/notices and source archives for bundled copyleft components.

The repository is [tallyline-sc/tallyline](https://github.com/tallyline-sc/tallyline). Updated 2026-12-21. Tallyline uses SQLite schema 28 and settings schema 9. An uncertain OCR draft can retain your local choice of game version across restarts without changing the saved readings. In [Settings](docs/user/desktop.md), choose how long a game version check stays valid for imports, from 0 to 30 minutes. This leaves the separate check before sending unchanged. After a coordinated backup, the [upgrade from schema 21 through 27](docs/panel-preparation.md#reopening-an-ocr-draft) changes only the database version marker. The [OCR Draft storage tests](crates/workflows/tests/cargo_review/stored_draft.rs) cover reopening local evidence. The [workspace](docs/user/desktop.md) lists saved drafts and opens their values for local inspection. You can view the masked location and shop panels for a selected page without the original screenshot. In the queue, **Save local draft** keeps the readings and masked sources for [one image](docs/user/desktop.md#review-one-shop-image) or [two compatible images](docs/user/desktop.md#compare-two-shop-images) on this device. Windows users can [import from confirmed folders](docs/user/desktop.md#import-screenshots-on-windows) on request. The [open-points register](docs/adr/0000-open-points.md) tracks trademark, Fan Kit/screenshot permissions, icon review, runtime prerequisites and installer acceptance. Source and package foundations do not establish a completed release.

In **Help → Diagnostics**, choose **Check file sizes** to see how much space masked OCR files use. The [local check](docs/panel-preparation.md#checking-local-file-sizes) leaves all files in place and keeps the totals out of support exports.

## Star Citizen fan content

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/fankit/MadeByTheCommunity_White.png">
    <img alt="Made By The Community" src="docs/images/fankit/MadeByTheCommunity_Black.png" width="150" height="150">
  </picture>
</p>

Star Citizen®, Roberts Space Industries® and Cloud Imperium ® are registered trademarks of Cloud Imperium Rights LLC

This site is not endorsed by or affiliated with the Cloud Imperium or Roberts Space Industries group of companies. All game content and materials are copyright Cloud Imperium Rights LLC and Cloud Imperium Rights Ltd.. Star Citizen®, Squadron 42®, Roberts Space Industries®, and Cloud Imperium® are registered trademarks of Cloud Imperium Rights LLC. All rights reserved.

The logo, the trademark line of the Fan Kit Guidelines §2b and the notice of the Fankit Agreement clause 2(g) above form one unit and are reproduced verbatim ([CONTRIBUTING.md](CONTRIBUTING.md)). The logo files are Cloud Imperium's artwork, used under the Fankit Agreement; they are not covered by this project's licence (`LicenseRef-Fankit-Agreement` in [REUSE.toml](REUSE.toml)).

## Disclaimer

Independent community project, not made or endorsed by UEX Corp and not affiliated with UEX Corp or Cloud Imperium Games / Roberts Space Industries.

### Unknown submission resolution

The manual queue can inspect an unknown attempt, record an explicit received or not-received decision and request a bounded read-only UEX evidence check. Not received retains the original unknown history; **Duplicate as new Draft** creates one separate unreviewed Report with the original observation time, game version and entered values. All release and send checks still apply. The schema 13 upgrade used settings schema 6. See the [current settings upgrade](docs/user/desktop.md#settings-upgrade). See [the queue record](docs/submission-queue.md) for safeguards and open acceptance gates.

### Partial row resolution checkpoint — 2026-11-04

Partial entries provide a passive **Inspect original attempt** for the original target, values and wire date. The queue shows each partial row as verified accepted, explicitly received/not received, rejected, not sent or unresolved. A bounded read-only check verifies each returned ID against the exact original account, terminal, commodity and attempted wire date. Once every row is resolved, tick the rows you want to correct. **Copy selected rows to a new Draft** preserves their original order, observation and values for complete review. The [selection](docs/submission-queue.md#copy-selected-rows) starts empty and excludes empty, accepted, withdrawn and unresolved rows. A refreshed price comparison keeps the original entered values eligible. The original request never resends. Exact verified production rows supply local accepted priors, while user statements create no IDs or withdrawal permission. See [the implementation and evidence limits](docs/submission-queue.md#partial-row-resolution-checkpoint--2026-11-04). Daily-quota reset, general lifecycle/withdrawal, native acceptance and an approved real-service dry run retain their gates.

## Daily token quota source checkpoint

Corrected 2026-11-04: the queue now retains the daily reset supplied for the exact attempted app token, pauses authenticated receipt reads and concurrent submissions for that token as soon as quota exhaustion is known, and resumes eligible work only through current send checks. Known token replacement keeps independent holds; account changes, cancellation and ordinary Retry cannot bypass them. The queue shows a reset check rather than a promised send time, and restart still requires renewed release. Schema 13/configuration 6 has source-bound previous12 backup/rollback contracts. See [the user guide](docs/user/desktop.md#daily-app-token-quota) and [source checkpoint](docs/submission-queue.md#token-quota-reset-checkpoint--2026-11-04); the explicit cooldown split and native/real-service acceptance remain open.

Corrected 2026-11-05: supplied-panel dumps preserve provably safe skewed title pixels, refuse unsupported header labels and use schema 2. Historical schema-one geometry requires regeneration and review; see [the panel contract](docs/panel-preparation.md).

## Explicit mixed-cooldown Reports

Corrected 2026-11-06: the queue's **Send the others now** action explicitly partitions mixed cooldowns into two released Reports while preserving values, decisions, screenshot evidence, observation time and optional affinity. It retains the original job history and repeats every normal send check for each replacement. Database schema 15/configuration 6 requires a coordinated backup before migration. See [the user guide](docs/user/desktop.md#send-the-other-rows-now) and [source checkpoint](docs/submission-queue.md#explicit-mixed-cooldown-split-checkpoint---2026-11-06). Complete M1, native and approved real-service acceptance remain open.


Corrected 2026-11-07: a permanent client-review refusal now offers **Duplicate as new Draft** once, preserving the original Report and attempt history while renewing all review and screenshot ownership decisions. A refusal requiring a new capture has no copy action. Database schema16/configuration6 uses coordinated backups and older-reader refusal. See [the queue checkpoint](docs/submission-queue.md#permanent-refusal-copy-checkpoint--2026-11-07) and [user guide](docs/user/desktop.md#copy-a-permanently-refused-report); complete M1 and general lifecycle/withdrawal acceptance remain open.

### Verified lifecycle read checkpoint

Verified production rows now show their saved UEX status, editability and check time, with automatic checks and account-throttled **Refresh lifecycle**. A positive decline or expiry revokes only its matching accepted local prior; original delivery and history remain retained. See the [current storage versions and backup requirements](docs/user/desktop.md#settings-upgrade), [the user guide](docs/user/desktop.md#check-a-submitted-rows-lifecycle) and [implementation/evidence limits](docs/submission-queue.md#verified-lifecycle-read-checkpoint--2026-11-07). The queue keeps each withdrawal result visible. Uncertain outcomes need a new explicit decision. General Submitted copying and full M1, native and real-service acceptance remain open.
